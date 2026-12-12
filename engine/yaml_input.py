"""Read authoring documents with duplicate-key detection."""

import yaml


class InputError(ValueError):
    pass


class UniqueLoader(yaml.SafeLoader):
    pass


def unique_mapping(loader, node):
    mapping = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node, deep=True)
        if not isinstance(key, str) or not key:
            raise InputError(f"line {key_node.start_mark.line + 1}: expected a string key")
        if key in mapping:
            raise InputError(f"line {key_node.start_mark.line + 1}: duplicate key {key!r}")
        mapping[key] = loader.construct_object(value_node, deep=True)
    return mapping


UniqueLoader.add_constructor("tag:yaml.org,2002:map", unique_mapping)
