"""A verdict for a program whose foreign code is only C, linked by gcc, without Rust's standard library.

`rattle_binary` always links the foreign code with rustc. This gives the same verdict for an image that a cc_binary
links. It uses parts of Rattle's Bazel rules that aren't meant for others, and leaves out one of their checks: that each
crate with foreign code has a path in `axioms`, since a C constructor runs without an import.
"""

load("@rattle//bazel:limits.bzl", "LIMIT_ATTRIBUTES")
load("@rattle//bazel:proofs.bzl", "PROOF_ATTRIBUTES", "ProofInfo", "prove_and_compile")

def _impl(ctx):
    image = ctx.executable.image
    options = ["--image", image.path, "-O3", "--foreign-stack", str(ctx.attr.foreign_stack)]
    for path in ctx.attr.foreign_axioms:
        options += ["--axiom", path]
    listed = ctx.actions.declare_file(ctx.label.name + ".verdict.axioms")
    linked = prove_and_compile(ctx, ctx.attr.crate[ProofInfo], options, [], [image], [listed])
    program = ctx.actions.declare_file(ctx.label.name)
    ctx.actions.symlink(output = program, target_file = linked)
    return [DefaultInfo(executable = program, files = depset([program, listed]))]

# Its name has to be the crate's, with a dot and a suffix.
c_linked_binary = rule(
    implementation = _impl,
    attrs = PROOF_ATTRIBUTES | LIMIT_ATTRIBUTES | {
        "crate": attr.label(doc = "NAME.crate of a rattle_binary with foreign code.", providers = [ProofInfo]),
        "foreign_axioms": attr.string_list(),
        "foreign_stack": attr.int(),
        "image": attr.label(doc = "A cc_binary of NAME.imports and the C libraries.", executable = True, cfg = "target"),
        "large": attr.bool(),
        "proof_megabytes": attr.int(),
        "threads": attr.int(default = 1),
        "_rattle": attr.label(default = "@rattle//bazel:rattle", executable = True, cfg = "target"),
    },
    executable = True,
)
