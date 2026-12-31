"""The real values of an API scan (issue #501): the objects it makes through the API before ZAP starts, and what stands for every ID,
every query parameter and every body that the example requests of the API reference (`crates/arch/api-examples`) leave open.

Each kind of object is made twice: number 1 for the DELETE of a route, number 2 for its other methods, so a route still finds its object
after ZAP deleted the other one. The collection that is deleted is one of its own, because its grants and row policies go with it.
"""
import time

from attack_scan_rules import ScanError

# The kinds of objects: the first part of their address, and a body that makes one (`{n}` is its number).
MADE = {
    "access-policies": {"name": "Scanned {n}"},
    "webhooks": {"name": "Scanned {n}", "url": "https://127.0.0.1:9/hook", "collections": ["articles"], "events": ["created"]},
    "tokens": {"name": "Scanned {n}", "role": "author"},
    "roles": {"name": "Scanned role {n}"},
    "users": {"email": "scanned-{n}@example.com", "password": "a scanned fixture key {n} unused", "roles": ["author"]},
    "permissions": {"role": "author", "collection": "scanned_{n}", "privilege": "select", "effect": "allow"},
    "policies": {"role": "author", "collection": "scanned_{n}", "privilege": "select", "name": "scanned",
                 "using": {"first": {"_eq": "a"}}},
}
FIELDS = [{"field": "first", "type": "string"}, {"field": "second", "type": "string"}]
COLLECTION = {"collection": "scanned_{n}", "fields": FIELDS}
ARTICLE = {"title": "Scanned {n}", "slug": "scanned-{n}", "status": "draft", "author": 1}
UPLOAD = (b'--scan\r\nContent-Disposition: form-data; name="file"; filename="scanned.txt"\r\nContent-Type: text/plain\r\n\r\nscanned'
          b"\r\n--scan--\r\n")
# What stands for an object the scan cannot make, such as a job: a well-formed ID of nothing.
NOTHING = "0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77"
# The query parameters every scanned route gets when it knows them. Some shut others out (a page by number, a cursor and a sum), so a
# route is scanned once for each set that holds a parameter it knows; a parameter in no set is left out.
QUERIES = [
    {"limit": 5, "offset": 0, "sort": "id", "fields": "*", "filter": '{"id":{"_neq":"0"}}', "search": "a", "locale": "en",
     "count": "matching", "collection": "articles", "action": "update", "from": "2026-01-01", "to": "2099-01-01", "zone": "UTC",
     "role": "author", "state": "failed", "format": "webp", "width": 100, "height": 100, "fit": "cover", "code": "a"},
    {"page": 1, "limit": 5, "aggregate": '{"count":"*"}', "item": 1, "collection": "articles", "user": NOTHING, "name": "mail.send",
     "rights": "true", "crop": "0,0,1,1", "quality": 80, "download": "true", "preview": "true", "error": "access_denied",
     "return": "/admin/"},
    {"after": "start", "limit": 5, "sort": "title"},
]


def filled(value, number):
    """`value` with `{n}` replaced in every text."""
    if isinstance(value, str):
        return value.replace("{n}", str(number))
    if isinstance(value, dict):
        return {key: filled(inner, number) for key, inner in value.items()}
    return [filled(inner, number) for inner in value] if isinstance(value, list) else value


def soon(days):
    """The moment `days` days from now, as the API reads it."""
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() + days * 86400))


def later(days):
    return {"action": "change", "run_at": soon(days), "changes": {"status": "archived"}}


class Things:
    """The objects of one scan. `login` is the sign-in of the person it runs as."""

    def __init__(self, admin, person):
        self.ids, self.login = {}, person.login
        for number in (3, 4, 5):
            self.make(admin, "/collections", COLLECTION, number)
        for number in (1, 2):
            self.make(admin, "/collections", COLLECTION, number)
            for kind, body in MADE.items():
                self.ids[kind, number] = self.make(admin, f"/{kind}", body, number)["id"]
            user = MADE["users"]
            person.visit("POST", "/auth/login", {key: filled(user[key], number) for key in ("email", "password")})
            sessions = admin.ask("GET", f"/users/{self.ids['users', number]}/sessions")[1]["data"]
            self.ids["session", number] = sessions[0]["id"]
            file = self.make(person, "/files", UPLOAD, number, "multipart/form-data; boundary=scan")["id"]
            self.ids["files", number] = self.ids["assets", number] = file
            article = self.make(person, "/items/articles", ARTICLE, number)["id"]
            self.ids["items", number] = article
            schedule = self.make(person, f"/items/articles/{article}/schedules", later(number), number)
            self.ids["schedule", number] = schedule["id"]
            index = self.make(admin, f"/indexes/scanned_{number}", {"fields": ["first", "second"]}, number)
            self.ids["index", number] = index["name"]
        self.collections = [row["collection"] for row in admin.ask("GET", "/collections")[1]["data"]]

    @staticmethod
    def make(person, path, body, number, kind="application/json"):
        status, answer = person.ask("POST", path, filled(body, number), kind)
        if status not in (200, 201):
            raise ScanError(f"POST {path} answered {status} while the objects of the scan were made: {answer}")
        return answer["data"]

    def value(self, path, name, method):
        """What stands for `{name}` in `path`, asked with `method`."""
        kind = path.split("/")[1]
        # The person that is deleted is gone before the routes below that person are asked.
        number = 1 if method == "delete" and not path.startswith("/users/{id}/") else 2
        if name == "collection":
            return "articles" if kind in ("items", "export") else self.collection(method, path, number)
        fixed = {"field": "first", "version": 1, "policy": self.ids["access-policies", number], "name": self.ids["index", number],
                 "schedule": self.ids["schedule", number], "session": self.ids["session", number]}
        return fixed.get(name, self.ids.get((kind, number), NOTHING))

    @staticmethod
    def collection(method, path, number):
        """The collection a route of the model works on: one of its own for each that would take it, its name or its order from the
        others."""
        own = {("delete", "/collections/{collection}"): 3, ("post", "/collections/{collection}/rename"): 4, ("put", "/fields/{collection}"): 5}
        return f"scanned_{own.get((method, path), number)}"

    def body(self, route):
        """The body of `route` where the example of the reference does not fit the objects of the scan, or None."""
        proof = {"password": self.login["password"]}
        return {
            "POST /auth/login": self.login,
            "POST /auth/{method}/start": self.login,
            "PUT /collections": {"collections": [{"collection": name} for name in self.collections]},
            "PATCH /collections/{collection}": {"meta": {"description": "Changed"}},
            "PUT /fields/{collection}": {"fields": ["second", "first", "id"]},
            "POST /indexes/{collection}": {"fields": ["second", "first"]},
            "POST /model/import": {"collections": [filled(COLLECTION, 6)]},
            "PATCH /policies/{id}": {"name": "renamed"},
            "PATCH /items/{collection}": {"keys": [self.ids["items", 2]], "data": {"title": "Changed"}},
            "POST /items/{collection}": {**ARTICLE, "title": "Added", "slug": "added"},
            "POST /items/{collection}/{id}/schedules": later(3),
            "DELETE /users/{id}/2fa": proof,
            "DELETE /users/{id}/sessions": proof,
            "DELETE /users/{id}/sessions/{session}": proof,
        }.get(route)
