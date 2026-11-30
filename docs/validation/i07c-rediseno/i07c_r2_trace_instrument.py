#!/usr/bin/env python3
"""Add read-only R2 trace lines to a disposable copy of types.rs."""

import argparse
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    source = args.source.read_text(encoding="utf-8")
    old = """            if !constructor_owns_site {
                if let Some(site) = error.primary_span.as_ref() {"""
    new = """            eprintln!(
                "R2TRACE cause={} span={:?} suppressed={}",
                cause,
                error.primary_span.as_ref().map(span_key),
                constructor_owns_site
            );
            if !constructor_owns_site {
                if let Some(site) = error.primary_span.as_ref() {"""
    assert source.count(old) == 1
    args.output.write_text(source.replace(old, new), encoding="utf-8")


if __name__ == "__main__":
    main()
