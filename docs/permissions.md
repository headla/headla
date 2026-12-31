# Permissions: who may do what

This page explains how to decide who sees and changes what, and ends with four [recipes](#recipes) to copy. The routes are in the
[API reference](reference/api-access.md); how the server enforces all this is in
[security/sessions-and-authorization.md](security/sessions-and-authorization.md).

A request below is written as its method and path with its body under it. Send it with the access token of an administrator, as
[the reference](reference/api.md) shows. A person who is no administrator can send them too, with these rights:

- A new role or a new access policy takes the right *Add* on *Roles & permissions*. Everything else about roles, grants and policies that
  is changed on this page takes the right *Edit* there.
- `POST /collections` takes the right *Add* on *Data model*.
- `POST /tokens` takes the right *Add* on *API tokens*, and only an administrator can make a token for a role that they do not hold
  themselves. An API token cannot make another token.

`ROLE_ID` and `POLICY_ID` stand for the `id` in the answer to the request that made the last role or the last access policy.

## Roles

A **role** is a named set of permissions, such as "Author". A person can hold several roles, and an API token holds one. Three roles are
always there:

| Role | Who has it |
|---|---|
| Anonymous (`anon`) | every visitor who is not signed in. Everyone else may read what it may read, too, so signing in never takes that away |
| Signed in (`authenticated`) | every person who is signed in, whatever their other roles (not an API token) |
| Administrator | the people you put in it. It may do everything, and no rule on this page limits it except its [allowed addresses](#allowed-addresses) |

A new role may do nothing until you give it something:

```http
POST /roles
{"name": "Reviewer", "description": "Reads every article and corrects the drafts"}
```

In the admin, roles are under Settings, Roles & permissions. The tab Permissions of a role has one row for each collection and for each
area of the admin (Users, API tokens, ...), with the actions See, Add, Edit and Delete.

## Grants

A **grant** says that a role may use one action on one collection or area. The API calls the actions `select` (See), `insert` (Add), `update`
(Edit) and `delete` (Delete), and an area `headla:users`, `headla:roles` and so on.

```http
POST /permissions
{"role": "ROLE_ID", "collection": "articles", "privilege": "select", "effect": "allow"}
```

There is one grant for each role, collection and action: sending it again replaces it, except that an allow sent without `presets` keeps
[the values filled in](#values-filled-in). To take a grant away, send `DELETE /permissions/{id}` with the `id` of the grant. Give See
together with Edit and Delete: nobody can change or delete an item that they may not see.

## "No", "Blocked" and what wins

Each cell of the table in the admin has one of four levels:

| Level | Means | In the API |
|---|---|---|
| No | this role does not give it; another role of the person still can | no grant |
| All | every item and every field | a grant with `"effect": "allow"` |
| Some | with limits: only some items, some fields or some values | an allow with `columns`, `presets` or a row policy |
| Blocked | nobody with this role may do it, whatever their other roles allow | a grant with `"effect": "deny"` |

The permissions of all roles of a person add up, and **Blocked wins over every allow**. Use No for "not from this role" and keep Blocked for
"never", since it also stops what a second role was meant to give. The Anonymous role cannot block anything, because everyone holds its read
grants.

```http
POST /permissions
{"role": "ROLE_ID", "collection": "articles", "privilege": "delete", "effect": "deny"}
```

## Field lists

`columns` limits a grant to some fields. A field that is not on the list is left out of what the role reads, cannot be used in a filter or a
sort, and is refused in a write: with `403` when the role may read the field, and otherwise with the same `400` as a field that does not
exist, so the answer does not give the field away. The `id` can always be read.

```http
POST /permissions
{"role": "ROLE_ID", "collection": "articles", "privilege": "update", "effect": "allow", "columns": ["title", "body"]}
```

The lists of several roles are joined, and a grant without a list gives every field. The list and the [rules for rows](#rules-for-rows) add
up apart from each other: a person who sees all fields of their own items with one role, and the titles of all items with another, sees all
fields of all items.

A field that is deleted leaves the lists. A list that becomes empty then gives no field but the `id`; it never turns into every field. A deleted
collection takes its grants with it. What is made later under the same name starts without the old access.

Two areas take a list too: *Users* (See, Add and Edit) and *Project settings* (See and Edit).

Some things no grant gives, because they decide who can sign in: only an administrator changes the sign-in providers, the mail server and the
from address, also when a role may edit all of *Project settings*. Such a role reads them, and its people find them locked. A request that
would change one is refused with `403`, and nothing of it is saved ([the rule](security/sessions-and-authorization.md)).

## Rules for rows

A **row policy** limits a grant to the items that match a filter, written as in [queries.md](queries.md). PostgreSQL itself enforces it, so
an item outside the rule is not found, not counted and not changed. `using` says which existing items the role reaches, `check` what an item
has to look like after it was saved. An Add has only a `check`; an Edit without a `check` uses its `using` for both.

```http
POST /policies
{"role": "ROLE_ID", "collection": "articles", "privilege": "update", "name": "Drafts only", "using": {"status": {"_eq": "draft"}}}
```

- A rule gives nothing by itself: the role also needs the grant. Save the rule **first** and the grant after it, so the role never has the
  grant without its limit.
- Two rules of a role for the same action add up: an item has to match only one of them. Conditions that all have to hold go into one rule.
- Rules of several roles add up in the same way. A role that has the grant and no rule reaches every item.

[reference/access-rules.md](reference/access-rules.md) lists every operator and every variable of a rule, each with an example.

A rule can name the person who asks and the time of the request:

| Value | Is |
|---|---|
| `{"_fn": "auth.uid"}` | the id of the signed-in person. An API token is no person, so it matches nothing |
| `{"_fn": "auth.person", "field": "email"}` | their email. Do not protect anything with `first_name` or `last_name`: people change their own names |
| `{"_fn": "auth.roles"}` | the roles they hold, for `_in` |
| `{"_fn": "now"}`, `{"_fn": "today"}` | the moment of the request and the start of today, both with an optional `offset` such as `"-7d"` |

## Values filled in

`presets` are values the server puts into fields that a save leaves out. They belong to an allow for `insert` or `update` on a collection. A
value is fixed, `{"_fn": "auth.uid"}` or `{"_fn": "now"}`.

```http
POST /permissions
{"role": "ROLE_ID", "collection": "articles", "privilege": "insert", "effect": "allow", "columns": ["title", "body"], "presets": {"status": "draft"}}
```

The server looks at the field list first, then fills in, then applies the rules for rows. So a preset may fill a field that the role may not
write itself, as `status` here: every article of a reviewer starts as a draft, and sending another `status` is refused. A field the role may
write is filled in only when it was left out. Administrators get no presets.

An allow that is sent again without `presets` keeps the ones it has. Send `"presets": null` or `"presets": {}` to clear them; a grant that
becomes a deny loses them too.

In the admin this is the part "Fill in" of the panel that Some opens for Add and Edit.

## Access policies

An **access policy** is a set of permissions with a name and without members, made to be used by several roles. It holds grants, field lists
and rules for rows as a role does: send its id as `role`.

```http
POST /access-policies
{"name": "Read the files", "description": "For every role that works with pictures"}
```

```http
POST /permissions
{"role": "POLICY_ID", "collection": "files", "privilege": "select", "effect": "allow"}
```

A policy gives nothing until it is attached to a role. Then its permissions count for the members of the role as if they were the role's
own, and what the policy blocks wins over every allow. An access policy is not a row policy: `/access-policies` are the named sets,
`/policies` the rules for rows.

Attach a policy to a role, and detach it again, with one request each. The first answers with the role, also when the policy was attached before; the second answers `204`:

```http
PUT /roles/ROLE_ID/access-policies/POLICY_ID
```

```http
DELETE /roles/ROLE_ID/access-policies/POLICY_ID
```

- The person needs the right *Edit* on *Roles & permissions*.
- The public role, the signed-in role and the Administrator role take no policy.
- A policy that is attached to a role cannot be deleted before it is detached.

In the admin this is the block "Policies" on the tab Details of the role: "Attach policy" and "Detach". The tab Permissions shows what comes
from a policy as "from" and the name of the policy.

## A role based on a role

A role can be based on one other role. Its members then also have everything the base gives, now and after each change of the base:

```http
POST /roles
{"name": "Lead reviewer", "based_on": "ROLE_ID"}
```

- It works one way: the members of the base get nothing from the new role.
- Permissions add up, and what the base blocks stays blocked.
- The limits of the base come along: its [allowed addresses](#allowed-addresses) and "Require two-factor".
- Its name and its switch "May use the admin" do not come along.
- A base can have a base itself, but no loop. The three roles that are always there cannot be a base or have one.
- `"based_on": null` in `PATCH /roles/{id}` ends it. A role that is a base cannot be deleted.

In the admin this is "Based on" on the tab Details of the role. The tab Permissions then
shows what counts for the members: a cell in which the base or an access policy has a say reads "from" and the name of it, also when the role
has a level of its own there. Its menu sets the role's own level and opens the base or the policies of the role.

## Allowed addresses

`ip_allow` limits a role to networks or single addresses, at most 100. An empty list, the default, allows every address.

```http
PATCH /roles/ROLE_ID
{"ip_allow": ["203.0.113.0/24", "2001:db8::/32"]}
```

From any other address the people and the API tokens of the role are refused with `403`, at the sign-in and at every request. With several
roles, each list has to hold the address. The list limits the person and not only the grants of the role: from outside they cannot use their
other roles either.

- Behind a reverse proxy set `HEADLA_TRUSTED_PROXIES` first, or every caller has the address of the proxy
  ([auth-security.md](auth-security.md#the-client-address-behind-a-reverse-proxy)).
- A list that would shut you out is refused. It cannot know that your address changes tomorrow; the way back in is in
  [security/sessions-and-authorization.md](security/sessions-and-authorization.md).
- In the admin the list is *Allowed addresses* on the tab *Two-factor* of the role.

## The switch "May use the admin"

Each role has this switch, on the tab Details; it is on for a new role. Off is for people who have no business in the admin, such as the
customers of a shop.

```http
PATCH /roles/ROLE_ID
{"admin_access": false}
```

One of the person's own roles with the switch on is enough to use the admin. The switch of the role "Signed in" counts only for a person
who has no other role, so it does not let in a customer whose own role has the switch off. An administrator can always use the admin.

**The switch protects no data**: the person still signs in to the API and does there what their grants allow. To keep someone away from
data, change the grants. An open session in the admin ends within 15 minutes after the switch goes off.

## API tokens

An app or a script uses an API token, made under Settings, API tokens or with the API. The answer shows the secret once.

```http
POST /tokens
{"name": "Website build", "role": "ROLE_ID"}
```

A token has exactly one role and may do what that role gives, with its base, its limits and its allowed addresses. It is no person: a rule
that names the signed-in person matches nothing for it, while a preset with `auth.uid` puts in the person who made the token. Make a role
of its own for each app, with only what the app needs.

A token never does what its maker may not do. `POST /tokens` answers `400` at the field `role` when another role of yours has a limit that
the role of the token does not have itself, from its base or from a policy:

- a block: the role of the token needs the same block;
- allowed addresses: the role of the token needs allowed addresses too, and each of them has to lie inside the other role's. With
  `203.0.113.0/24` on the other role, `203.0.113.9/32` is fine.

When you get such a role later, your token is refused with `401 INVALID_TOKEN` until the role is taken away or the role of the token has the
limit too. The same happens when you lose the role of the token.

A block on the role "Signed in" counts too. Everyone has that role and nobody can take it away, so such a block refuses the tokens of every
maker who is not an administrator, those that are there and new ones, until the role of the token has the same block or the block on
"Signed in" is removed. An administrator can make a token for every role.

## Recipes

Each recipe has the steps in the admin and the same thing as requests. A refusal is `403 PERMISSION_DENIED`, unless the recipe says
something else.

### The collection of the recipes

The recipes use a collection of posts. `author` holds the id of a person, `status` is `draft` or `published`:

```http
POST /collections
{
  "collection": "posts",
  "fields": [
    {"field": "title", "type": "string"},
    {"field": "status", "type": "string", "schema": {"default_value": "draft"}, "meta": {"options": {"choices": ["draft", "published"]}}},
    {"field": "author", "type": "uuid", "schema": {"foreign_key_table": "users"}}
  ]
}
```

With a collection of your own, use its names. The field that holds the owner has to be able to hold a person, as described in
[data-model.md](data-model.md#a-field-that-points-at-the-users).

### Authors edit only their own posts

Everyone with the role reads all posts, writes new ones in their own name and changes only those.

**In the admin**

1. Open *Settings*, *Roles & permissions* and press *New role*. Give it the *Name* "Post author" and press *Create role*.
2. On the tab *Permissions*, in the row of the posts, set *See* to *All*.
3. Set *Add* to *Some*. Under *Which values may they save?* choose *Only values that keep the item as their own*, and under *Who owns an
   item?* the field Author. Under *Fill in* add the field Author and choose *The signed-in person*. Press *Done*.
4. Set *Edit* to *Some*. Under *Which items?* choose *Only their own* and the field Author. Answer *Which values may they save?* as in step
   3, so nobody gives a post away. Press *Done*.
5. Leave *Delete* at *No*. On the tab *Members*, add the authors.

**With the API**

```http
POST /roles
{"name": "Post author"}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "posts", "privilege": "select", "effect": "allow"}
```

```http
POST /policies
{"role": "ROLE_ID", "collection": "posts", "privilege": "insert", "name": "In their own name", "check": {"author": {"_eq": {"_fn": "auth.uid"}}}}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "posts", "privilege": "insert", "effect": "allow", "presets": {"author": {"_fn": "auth.uid"}}}
```

```http
POST /policies
{
  "role": "ROLE_ID", "collection": "posts", "privilege": "update", "name": "Their own posts",
  "using": {"author": {"_eq": {"_fn": "auth.uid"}}},
  "check": {"author": {"_eq": {"_fn": "auth.uid"}}}
}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "posts", "privilege": "update", "effect": "allow"}
```

**Try it.** An author sends `POST /items/posts` with only a title: the answer has their id as `author`, and they can change the post.
Changing the post of someone else is refused, and so is a new post with another person as `author`.

### The public reads only published items

Visitors see the published posts and nothing else. This is what a website reads without a token.

**In the admin**

1. Open *Settings*, *Roles & permissions* and the role *Anonymous*.
2. On the tab *Permissions*, in the row of the posts, set *See* to *Some*. Under *Which items?* choose *Items that match a rule*, then the
   field Status, *is* and the value `published`. Press *Done*.
3. Leave *Add*, *Edit* and *Delete* at *No*.

**With the API**

```http
POST /policies
{"role": "anon", "collection": "posts", "privilege": "select", "name": "Published only", "using": {"status": {"_eq": "published"}}}
```

```http
POST /permissions
{"role": "anon", "collection": "posts", "privilege": "select", "effect": "allow"}
```

Add `"columns": ["title", "status"]` to the grant to keep the other fields to yourself.

**Try it.** Without a token `GET /items/posts` answers with the published posts. A draft asked for by its id is answered with `404`, in
the same words as an id that does not exist, and every write is refused.

### The help desk changes names and not roles

The help desk finds people and corrects their names. It cannot give anyone a role, nor set a password.

**In the admin**

1. Open *Settings*, *Roles & permissions* and press *New role*. Give it the *Name* "Help desk" and press *Create role*.
2. On the tab *Permissions*, in the row *Users*, set *See* to *All*.
3. Set *Edit* to *Some*. Under *Which fields?* choose *Only chosen fields* and keep only *First name* and *Last name* ticked. Press *Done*.
4. Leave *Add* and *Delete* at *No*. On the tab *Members*, add the people of the help desk.

**With the API**

```http
POST /roles
{"name": "Help desk"}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "headla:users", "privilege": "select", "effect": "allow"}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "headla:users", "privilege": "update", "effect": "allow", "columns": ["first_name", "last_name"]}
```

**Try it.** A member sends `PATCH /users/{id}` with a new `first_name`: it is saved. The same request with `roles` or `password` added is
refused, and nothing of it is saved.

### A role that works from the office only

People with the role read the posts from the network of the office, here `203.0.113.0/24`, and are refused from everywhere else.

**In the admin**

1. Open *Settings*, *Roles & permissions* and press *New role*. Give it the *Name* "Office" and press *Create role*.
2. On the tab *Permissions*, in the row of the posts, set *See* to *All*.
3. On the tab *Two-factor*, type `203.0.113.0/24` under *Allowed addresses* and press *Save*.
4. On the tab *Members*, add the people.

**With the API**

```http
POST /roles
{"name": "Office", "ip_allow": ["203.0.113.0/24"]}
```

```http
POST /permissions
{"role": "ROLE_ID", "collection": "posts", "privilege": "select", "effect": "allow"}
```

**Try it.** From 203.0.113.7 a member gets an answer to `GET /items/posts`. From 198.51.100.7 the same request is refused, and so is the
sign-in.
