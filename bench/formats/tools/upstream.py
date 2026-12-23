"""How do the projects that we might send changes to treat changes from outside? Needs `gh`, logged in.

GitHub's answers change every day, so the result is a snapshot, with its date.
"""

import datetime as dt
import json
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPOS = ["YuhanLiin/micropb", "tokio-rs/prost", "protocolbuffers/protobuf", "protocolbuffers/protobuf-go", "bufbuild/buf", "bufbuild/protovalidate",
         "asyncapi/spec", "asyncapi/bindings", "asyncapi/modelina", "asyncapi/generator", "asyncapi/diff", "asyncapi/parser-js"]
QUERY = """query($q: String!, $after: String, $owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    stargazerCount isArchived pullRequests(states: OPEN) { totalCount }
    defaultBranchRef { target { ... on Commit { committedDate } } }
  }
  search(query: $q, type: ISSUE, first: 100, after: $after) {
    issueCount pageInfo { hasNextPage endCursor }
    nodes { ... on PullRequest { state createdAt closedAt mergedAt authorAssociation author { login __typename } } }
  }
}"""
when = lambda s: dt.datetime.fromisoformat(s)
now = dt.datetime.now(dt.timezone.utc)
year = (now - dt.timedelta(days=365)).date()


def look(repo):
    owner, name = repo.split("/")
    prs, after = [], None
    for _ in range(4):  # At most the 400 newest.
        cmd = ["gh", "api", "graphql", "-f", f"query={QUERY}", "-f", f"q=repo:{repo} is:pr created:>={year} sort:created-desc", "-f", f"owner={owner}", "-f", f"name={name}"]
        r = subprocess.run(cmd + (["-f", f"after={after}"] if after else []), capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"{repo}: {r.stderr}")
        d = json.loads(r.stdout)["data"]
        prs += d["search"]["nodes"]
        after = d["search"]["pageInfo"]["endCursor"]
        if not d["search"]["pageInfo"]["hasNextPage"]:
            break
    people = [p for p in prs if p["author"] and p["author"]["__typename"] == "User" and "bot" not in p["author"]["login"].lower()]
    outside = [p for p in people if p["authorAssociation"] not in ("OWNER", "MEMBER", "COLLABORATOR")]
    merged = [p for p in outside if p["mergedAt"]]
    closed = [p for p in outside if p["state"] == "CLOSED"]
    days = [(when(p["mergedAt"]) - when(p["createdAt"])).total_seconds() / 86400 for p in merged]
    info = d["repository"]
    return {
        "repo": repo, "stars": info["stargazerCount"], "archived": info["isArchived"],
        "days since last commit": (now - when(info["defaultBranchRef"]["target"]["committedDate"])).days,
        "open now": info["pullRequests"]["totalCount"], "looked at": len(prs), "from people": len(people),
        "outside": len(outside), "outside merged": len(merged), "outside refused or withdrawn": len(closed), "outside still open": len(outside) - len(merged) - len(closed),
        "median days to merge": round(statistics.median(days), 1) if days else None,
    }


with ThreadPoolExecutor(4) as pool:
    rows = list(pool.map(look, REPOS))
Path(__file__).parent.parent.joinpath("results/upstream.json").write_text(json.dumps({"date": str(now.date()), "since": str(year), "projects": rows}, indent=1) + "\n")
