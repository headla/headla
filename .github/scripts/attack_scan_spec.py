"""The OpenAPI documents an API scan attacks (issue #501), with real values in them.

A scanner that knows only the types of the document asks for `/items/collection/0?sort=sort` and meets a refusal on nearly every route, so
nothing behind the checks of the address and the query is tested. So the values of `attack_scan_things.py` and the example requests of
the API reference stand in the document as its examples, and ZAP starts from requests that work.
"""
import copy
import re

from attack_scan_things import NOTHING, QUERIES

METHODS = ("get", "post", "put", "patch", "delete")


def documents(document, base, examples, things):
    """`document` of the server at `base` once for each set of QUERIES: the first holds every route, the others only the routes that
    know a parameter no set before them had."""
    seen, made = set(), []
    for query in QUERIES:
        ready = {**copy.deepcopy(document), "servers": [{"url": base}]}
        ready["paths"] = {path: kept for path, item in ready["paths"].items() if (kept := {
            method: operation for method, operation in item.items() if method in METHODS and (
                not made or any(p["in"] == "query" and p["name"] in query and p["name"] not in seen
                                for p in operation.get("parameters", [])))})}
        for path, item in ready["paths"].items():
            for method, operation in item.items():
                route = f"{method.upper()} {path}"
                fill(operation, route, examples.get(route, {}), query, things)
        seen.update(query)
        made.append(ready)
    return made


def fill(operation, route, example, query, things):
    """Write the values of `route` into its `operation`; a query parameter without one is taken out."""
    method, path = route.split(" ")
    shown = dict(text.split("=", 1) for text in example.get("query", []))
    kept = []
    for parameter in operation.get("parameters", []):
        name = parameter["name"]
        if parameter["in"] == "path":
            value = things.value(path, name, method.lower())
            # The reference names what the scan does not make, such as the provider `google`.
            value = example.get("path", {}).get(name, NOTHING) if value == NOTHING else value
        else:
            value = shown.get(name, query[name]) if name in query else None
        if value is not None:
            kind = "integer" if isinstance(value, int) else "string"
            kept.append({**parameter, "example": value, "schema": {"type": kind}})
    operation["parameters"] = kept
    content = operation.get("requestBody", {}).get("content", {}).get("application/json")
    body = things.body(route) or example.get("body")
    if content is not None and body is not None:
        content["example"] = body


def addresses(document):
    """(method, address) of every route of a prepared document, without its query."""
    return [(method.upper(), re.sub(r"\{(\w+)\}", lambda name: str(next(
        p["example"] for p in operation["parameters"] if p["name"] == name[1])), path))
            for path, item in document["paths"].items() for method, operation in item.items()]
