"""PyTorch policy/value models for the same padded decision batches."""

import torch
from torch import nn
from torch.nn import functional as F

from hwn_codec import ACTION_BASE, MAX_CARDS, POL_CTX, SHAPES, STATE_BASE, read_hwn4, write_hwn4


class HWN4TorchNet(nn.Module):
    """Rust's row-major HWN4 parameters, with the bias added in the context projection."""

    def __init__(self):
        super().__init__()
        for name, shape in SHAPES.items():
            self.register_parameter(name, nn.Parameter(torch.empty(shape)))
        for name, weight in self.named_parameters():
            if name == "card_emb":
                nn.init.uniform_(weight, -0.15, 0.15)
            elif weight.ndim == 2:
                limit = (2 / weight.shape[1]) ** 0.5 * 0.5
                nn.init.uniform_(weight, -limit, limit)
            else:
                nn.init.zeros_(weight)

    @torch.no_grad()
    def load_hwn4(self, path):
        for name, values in read_hwn4(path).items():
            weight = getattr(self, name)
            weight.copy_(torch.tensor(values, dtype=weight.dtype).reshape(weight.shape))

    def export_hwn4(self, path):
        weights = {name: weight.detach().flatten().float().cpu().tolist()
                   for name, weight in self.named_parameters()}
        write_hwn4(path, weights)

    def embed(self, ids):
        return F.embedding(ids.clamp(0, MAX_CARDS - 1), self.card_emb).masked_fill(
            ids.unsqueeze(-1) < 0, 0
        )

    def forward(self, state_base, state_ids, action_bases, action_ids):
        board = state_ids[:, :3]
        sizes = (board >= 0).sum(dim=-1, keepdim=True).clamp_min(1)
        pooled = (self.embed(board).sum(dim=-2) / sizes).flatten(1)
        state = torch.cat((state_base, pooled), dim=-1)
        value = F.silu(F.linear(state, self.val_w1, self.val_b1))
        value = F.silu(F.linear(value, self.val_w2, self.val_b2))
        value = F.linear(value, self.val_w3, self.val_b3).squeeze(-1).tanh()

        context = F.silu(F.linear(state, self.pol_ctx_w, self.pol_ctx_b))
        action = torch.cat((action_bases, self.embed(action_ids).flatten(-2)), dim=-1)
        action = F.silu(F.linear(action, self.pol_act_w, self.pol_act_b))
        ctx_projection = F.linear(context, self.pol_h_w[:, :POL_CTX], self.pol_h_b)
        act_projection = F.linear(action, self.pol_h_w[:, POL_CTX:])
        hidden = F.silu(ctx_projection.unsqueeze(1) + act_projection)
        logits = F.linear(hidden, self.pol_out_w, self.pol_out_b).squeeze(-1)
        return value, logits


class ResidualBlock(nn.Module):
    def __init__(self, width):
        super().__init__()
        self.branch = nn.Sequential(
            nn.LayerNorm(width), nn.Linear(width, 2 * width),
            nn.SiLU(), nn.Linear(2 * width, width),
        )

    def forward(self, inputs):
        return inputs + self.branch(inputs)


class HWN5ResAttentionNet(nn.Module):
    """Zone-aware set attention and a residual trunk shared by value and policy."""

    MAX_CARDS = 1024

    def __init__(self):
        super().__init__()
        width = 256
        self.card_emb = nn.Embedding(self.MAX_CARDS, width)
        self.zone_emb = nn.Parameter(torch.zeros(4, width))
        self.state_proj = nn.Linear(STATE_BASE, width)
        self.attn_norm = nn.LayerNorm(width)
        self.attention = nn.MultiheadAttention(width, num_heads=8, batch_first=True)
        self.trunk = nn.Sequential(*(ResidualBlock(width) for _ in range(5)), nn.LayerNorm(width))
        self.value = nn.Linear(width, 1)
        self.action_proj = nn.Linear(ACTION_BASE + 2 * width, width)
        self.policy = nn.Sequential(ResidualBlock(width), nn.LayerNorm(width), nn.Linear(width, 1))

    def forward(self, state_base, state_ids, action_bases, action_ids):
        token = self.state_proj(state_base).unsqueeze(1)
        cards = self.card_emb(state_ids.clamp(0, self.MAX_CARDS - 1))
        cards = (cards + self.zone_emb[:, None, :]).flatten(1, 2)
        tokens = self.attn_norm(torch.cat((token, cards), dim=1))
        # The state token stays visible even when every card set is empty.
        masked = F.pad(state_ids.flatten(1) < 0, (1, 0), value=False)
        attended, _ = self.attention(tokens[:, :1], tokens, tokens, key_padding_mask=masked,
                                     need_weights=False)
        context = self.trunk((token + attended).squeeze(1))
        value = self.value(context).squeeze(-1).tanh()

        cards = self.card_emb(action_ids.clamp(0, self.MAX_CARDS - 1))
        cards = cards.masked_fill(action_ids.unsqueeze(-1) < 0, 0)
        action = self.action_proj(torch.cat((action_bases, cards.flatten(-2)), dim=-1))
        logits = self.policy(action + context.unsqueeze(1)).squeeze(-1)
        return value, logits
