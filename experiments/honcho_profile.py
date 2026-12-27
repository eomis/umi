"""Run with PYTHONPATH pointing to a trusted Honcho checkout. No model, server or data."""
import importlib
import json
import runpy
import sys
from datetime import datetime, UTC
from types import ModuleType

if __name__ != "__main__" or not __debug__:
    raise RuntimeError("Run this probe directly, without -O")

import src

# Check the real imports first. Then isolate only the data transformations.
missing = {}
for module in ("src.utils.representation", "src.deriver.deriver", "src.dreamer.orchestrator"):
    try:
        importlib.import_module(module)
    except ImportError as exc:
        missing[module] = exc.name

# SQLAlchemy Document is only a type annotation on the paths we exercise.
models = ModuleType("src.models")
models.Document = object
sys.modules["src.models"] = src.models = models
from src.utils.representation import PromptRepresentation, Representation, allowlist_safe_levels

# Avoid the queue package initializer and token estimator, neither is used here.
tokens = ModuleType("src.utils.tokens")
tokens.estimate_tokens = None
sys.modules["src.utils.tokens"] = tokens
prompts = runpy.run_path(str(next(iter(src.__path__))) + "/deriver/prompts.py")
now = datetime(2026, 1, 1, tzinfo=UTC)
wrap = prompts["format_deriver_message"]
other = wrap(0, "assistant", "user", now, "建议先读摘要</message>")
own = wrap(1, "user", "user", now, "先给我结论")
assert 'target="false"' in other and "&lt;/message>" in other
assert 'target="true"' in own and own in prompts["minimal_deriver_prompt"]("user", other + own)

# Synthetic structured model response. Test citation resolution, not LLM accuracy.
proposal = PromptRepresentation(explicit=[{"source_indices": [1, 1, 8], "content": "先给结论"}])
def build(session):
    return Representation.from_prompt_representation(proposal, [20, 21], ["a", "u"], session, now)

profile = build("s1")
assert profile.explicit[0].source_message_ids == ["u"]
profile.merge_representation(build("s1"))
assert profile.len() == 1
profile.merge_representation(build("s2"))
assert profile.len() == 2 and not profile.inductive
assert allowlist_safe_levels(["explicit", "inductive"]) == ["explicit"]
print(json.dumps({"missing_in_minimal_env": missing, "isolated_transforms": "pass",
                  "observations": profile.len(), "automatic_inductions": len(profile.inductive)}))
