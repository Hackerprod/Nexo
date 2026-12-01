#!/usr/bin/env python3
"""Patch a disposable types.rs copy with D14 counters; never patch the product tree."""

import argparse
from pathlib import Path


def replace_once(text, before, after):
    count = text.count(before)
    if count != 1:
        raise SystemExit(f"instrumentation anchor occurs {count} times: {before[:80]!r}")
    return text.replace(before, after, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = args.input.read_text(encoding="utf-8")
    counters = ("CAPTURE", "CAPTURE_NODES", "CAPTURE_SIZE", "CAPTURE_MAX",
                "NAME_READ", "EQUALITY", "JOURNAL", "CONNECT", "CONNECT_SIZE",
                "MOVED", "ROOT_HOPS", "CLOSURE", "WAIT_RECORDS",
                "SCOPE_COPY_ITEMS", "SCOPE_MAX", "SCOPE_PUSH", "CHECKER_CLONE")
    declarations = "\n".join(
        f"static D14_{key}: std::sync::atomic::AtomicU64 = "
        "std::sync::atomic::AtomicU64::new(0);" for key in counters
    )
    data = replace_once(data, "impl InferenceGraph {\n",
                        declarations + "\n\nimpl InferenceGraph {\n")

    def inc(name, expr="1"):
        return (f"D14_{name}.fetch_add({expr}, "
                "std::sync::atomic::Ordering::Relaxed);\n")

    data = replace_once(
        data,
        "fn capture_read_context(&self, epoch: EqualityId, left: &Type, right: &Type) -> ReadContext {\n",
        "fn capture_read_context(&self, epoch: EqualityId, left: &Type, right: &Type) -> ReadContext {\n"
        + inc("CAPTURE"),
    )
    data = replace_once(data, "while let Some(id) = pending_nodes.pop() {\n",
                        "while let Some(id) = pending_nodes.pop() {\n" + inc("CAPTURE_NODES"))
    data = replace_once(data, "ReadContext { epoch, components }\n",
                        inc("CAPTURE_SIZE", "components.len() as u64") +
                        "D14_CAPTURE_MAX.fetch_max(components.len() as u64, "
                        "std::sync::atomic::Ordering::Relaxed);\n"
                        "ReadContext { epoch, components }\n")
    data = replace_once(data, "fn begin_equality(&mut self, left: Type, right: Type, found: Span) -> EqualityId {\n",
                        "fn begin_equality(&mut self, left: Type, right: Type, found: Span) -> EqualityId {\n"
                        + inc("EQUALITY"))
    data = replace_once(data, "let journal = self.node_journals.pop().expect(\"node journal\");\n",
                        "let journal = self.node_journals.pop().expect(\"node journal\");\n"
                        + inc("JOURNAL", "journal.order.len() as u64"))
    data = replace_once(data, "journal.before.insert(id, self.type_nodes.get(&id).cloned());\n",
                        "let scopes = self.type_nodes.get(&id).map_or(0, |node| node.branch_join_scopes.len()) as u64;\n"
                        + inc("SCOPE_COPY_ITEMS", "scopes") +
                        "D14_SCOPE_MAX.fetch_max(scopes, std::sync::atomic::Ordering::Relaxed);\n"
                        "journal.before.insert(id, self.type_nodes.get(&id).cloned());\n")
    data = replace_once(data, "fn connect_published_components(&mut self, components: &HashSet<u64>) {\n",
                        "fn connect_published_components(&mut self, components: &HashSet<u64>) {\n"
                        + inc("CONNECT") + inc("CONNECT_SIZE", "components.len() as u64"))
    data = replace_once(data, "let moved = self.published_members.remove(&small).unwrap();\n",
                        "let moved = self.published_members.remove(&small).unwrap();\n"
                        + inc("MOVED", "moved.len() as u64"))
    data = replace_once(data, "while let Some(&parent) = self.published_parents.get(&component) {\n",
                        "while let Some(&parent) = self.published_parents.get(&component) {\n"
                        + inc("ROOT_HOPS"))
    data = replace_once(data, "components.extend(members.iter().copied());\n",
                        inc("CLOSURE", "members.len() as u64") +
                        "components.extend(members.iter().copied());\n")
    data = replace_once(data, "for earlier in &mut self.equality_records {\n",
                        "for earlier in &mut self.equality_records {\n" + inc("WAIT_RECORDS"))
    data = replace_once(data,
                        "let context = self.graph.capture_read_context(\n                                        epoch,\n",
                        inc("NAME_READ") +
                        "let context = self.graph.capture_read_context(\n                                        epoch,\n")
    data = replace_once(data, ".branch_join_scopes\n                .push(scope);\n",
                        ".branch_join_scopes\n                .push(scope);\n" + inc("SCOPE_PUSH"))
    clone_anchor = "AtomicSnapshot::Checker(Box::new(self.clone()))"
    if data.count(clone_anchor) != 3:
        raise SystemExit("unexpected Checker clone sites")
    data = data.replace(clone_anchor,
                        "{ " + inc("CHECKER_CLONE").strip() + " " + clone_anchor + " }")

    loads = ", ".join(
        f"{key.lower()}={{}}" for key in counters
    )
    values = ", ".join(
        f"D14_{key}.load(std::sync::atomic::Ordering::Relaxed)" for key in counters
    )
    data += ("\nimpl Drop for InferenceGraph {\n"
             "    fn drop(&mut self) {\n"
             "        if self.equality_clock.get() > 100 {\n"
             f"            eprintln!(\"D14 {loads}\", {values});\n"
             "        }\n"
             "    }\n"
             "}\n")
    args.output.write_text(data, encoding="utf-8")


if __name__ == "__main__":
    main()
