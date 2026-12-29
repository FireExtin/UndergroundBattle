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


def local_decision(header, event):
    """Extract the committed action, excluding response setup and parameterized menus."""
    receipt = event.get("receipt")
    if not receipt or receipt != event.get("sent") or event.get("accepted") is False:
        return None
    command = receipt["action"]
    chosen = event["chosen"]
    if command["kind"] in ("passResponse", "cancelAndPass"):
        if chosen != {"kind": "pass"}:
            return None
    elif command["kind"] not in ("game", "submitResponse") or command["action"] != chosen:
        return None
    view = event["view"]
    legal = view["legalActions"]
    if len(legal) <= 1:
        return None
    for i, action in enumerate(legal):
        if chosen == {k: v for k, v in action.items()
                      if k not in ("id", "label", "description", "amountRange", "sourceZoneId")}:
            player = next(p for p in view["players"] if p["id"] == view["you"])
            winner = header["winnerTeam"]
            return dict(source="UWProLocalArenaEvents-v1", roomId=header["roomId"], winnerTeam=winner,
                        seat=player["seat"], team=player["team"], version=view["version"],
                        outcome=0 if winner is None else (1 if player["team"] == winner else -1),
                        supervision="behavior", executedIndex=i, view=view)
