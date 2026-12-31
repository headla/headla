# Relations

Generated from the relation recipe registry (`crates/core/src/model/recipes`) and the relation kind registry (`crates/core/src/model/relations`): do not edit by hand.
A recipe is a way a person relates two collections in the data model editor; its form and diagram are in `admin/src/presentation/relations`. A relation kind is how a field is stored; its SQL is the module of the same name in `crates/db/src/repositories/model/relations`.
Run `cargo test -p headla-arch --test registries -- --ignored bless` after adding or changing either.

## Recipes

### m2o

**Many-to-one**. Each item points at one item of another collection: a field holds its id.

* Icon: `link`
* Changes: a field of the collection it starts at

### o2m

**One-to-many**. One item has many items of another collection: each of those holds the id of the one.

* Icon: `list`
* Changes: a field of the other collection, or a junction collection

### m2m

**Many-to-many**. Items of two collections link to each other through a junction collection that holds one row for each link.

* Icon: `git-merge`
* Changes: a field of the other collection, or a junction collection

### o2o

**One-to-one**. Each item points at one item of another collection, and each of those is pointed at by one item at most: the database enforces it.

* Icon: `link-2`
* Changes: a field of the collection it starts at

## Kinds

### m2o

**Many-to-one**. Each item points at one item of another collection.

* Icon: `link`
* A field holds: one target
* When the target is deleted: set to empty
* Default control: `relation`; default format: `related-item-title`
* A nested change is written before the item that holds the field (the item needs their keys)

### o2m

**One-to-many**. An item holds a list of items of another collection, each of which points back at it.

* Icon: `list`
* A field holds: a list of targets
* When the target is deleted: set to empty
* Default control: `list-picker`; default format: `related-items`
* A nested change is written after the item that holds the field (they need its key)

### m2m

**Many-to-many**. Items of two collections link to each other through a junction collection; an item holds a list of the ones it links to.

* Icon: `git-merge`
* A field holds: a list of targets
* When the target is deleted: set to empty
* Default control: `tag-picker`; default format: `related-items`
* A nested change is written after the item that holds the field (they need its key)

### o2o

**One-to-one**. Each item points at one item of another collection, and each of those is pointed at by one item at most.

* Icon: `link-2`
* A field holds: one target
* When the target is deleted: set to empty
* Default control: `linked-item`; default format: `related-item-title`
* A nested change is written before the item that holds the field (the item needs their keys)

### o2o-inverse

**One-to-one (other side)**. An item shows the one item of another collection that points at it.

* Icon: `link-2`
* A field holds: one target
* When the target is deleted: set to empty
* Default control: `linked-item`; default format: `related-item-title`
* A nested change is written after the item that holds the field (they need its key)

