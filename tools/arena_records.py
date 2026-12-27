"""Remove credentials and player labels before exporting decisions."""

import re


def redact_bot_trace(trace):
    view = trace["view"]
    names = {player["name"]: f"p{player['seat']}" for player in view["players"]}
    for player in view["players"]:
        player["name"] = f"p{player['seat']}"
        deck_name = player.pop("deckName", "")
        if deck_name:
            names.setdefault(deck_name, "牌组")
    if view.get("yourDeck") is not None:
        for key in ("id", "name", "description", "updatedAt"):
            view["yourDeck"].pop(key, None)
    pattern = re.compile("|".join(map(re.escape, sorted(names, key=len, reverse=True)))) if names else None

    def redact(value):
        if isinstance(value, dict):
            for key in ("inviteCode", "token", "tokenHash", "authorization", "deckDraft"):
                value.pop(key, None)
            for key, item in value.items():
                if pattern and key in ("text", "title", "label", "description", "playerName", "invalidReason") and isinstance(item, str):
                    value[key] = pattern.sub(lambda match: names[match[0]], item)
                else:
                    redact(item)
        elif isinstance(value, list):
            for item in value:
                redact(item)

    redact(trace)
    return trace
