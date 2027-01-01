"""Reads every example with the Python types from Modelina, and writes it again. Prints one JSON object."""

import importlib
import json
import re
import sys

sys.path.insert(0, sys.argv[1])
same, total, changed = 0, 0, {}
for line in open(sys.argv[2]):
    x = json.loads(line)
    total += 1
    try:
        module = importlib.import_module("asyncapimodels." + re.sub(r"(?<!^)(?=[A-Z])", "_", x["Name"]).lower())
        m = getattr(module, x["Name"]).model_validate(json.loads(line)["Body"])
        got = json.loads(m.model_dump_json(by_alias=True, exclude_none=True))
    except Exception as e:  # noqa: BLE001
        got = f"{type(e).__name__}: {str(e).splitlines()[0]}"
    if got == x["Body"]:
        same += 1
    else:
        changed.setdefault(x["Name"], f"{json.dumps(x['Body'])} became {got if isinstance(got, str) else json.dumps(got)}"[:400])
print(json.dumps({"messages": total, "asyncapi": same, "asyncapi changed": changed}))
