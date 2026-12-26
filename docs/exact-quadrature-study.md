# Exact rational polynomial quadrature study

This standalone mathematical module is separate from Lucent's production
adaptive floating-point quadrature. For one to eight strictly increasing
rational nodes on [0,1], it integrates each Lagrange basis polynomial exactly
to derive its weights. The input node numerator and denominator are bounded
to 128 bits, and sample values to 4096 bits. Negative weights are possible;
the result is not an error bound or a numerical recommendation.

The rule integrates every polynomial of degree less than the number of nodes.
Native tests check all nonempty subsets of a seven-node grid against the
closed monomial integral 1/(d+1), known trapezoid and Simpson weights,
reflection, and eight clustered rational nodes with a 100-bit denominator.
The detached degree witness independently checks successive exact monomial
moments, including the first differing degree and its residual. On the 127
seven-node subsets, 60 rules have negative weights and 12 exceed the minimum
interpolatory degree. These are finite study results, not universal guarantees.
Composite panel rules use exact affine maps and merge shared boundary nodes;
known signed Simpson panels preserve cubic integrals with quartic residual
1/60. Next: canonical detached codec and offline source package.

### Detached canonical text

`exact_quadrature_codec` emits a versioned canonical text certificate containing the ordered rational nodes and weights, exact degree and first failed monomial residual, and the nonnegative-weight diagnostic. Fractions are reduced with positive denominators; text and ratio lengths have explicit limits, and the encoder emits only values the decoder accepts. The decoder independently replays every certified moment, rejecting changed or noncanonical records. This is exact finite polynomial evidence, not a numerical error estimate.

### Standalone native entrypoint

From the pinned Rust checkout after native prerequisites are built:

```sh
cargo run --locked --bin quadrature-study -- rule 0/1,1/2,1/1
cargo run --locked --bin quadrature-study -- verify examples/quadrature-simpson.cert
cargo run --locked --bin quadrature-study -- composite examples/quadrature-simpson.cert -1/1,0/1,1/1 4
```

The bundled exact Simpson witness has degree 3 and residual 1/120 on the unit interval. The signed two-panel result merges the common zero node, yielding five nodes and quartic residual 1/60. Native tests execute the actual binary, including invalid input controls. The ordinary Lucent binary remains the default.

### Reproducible minimal source archive

`python3 scripts/package-exact-quadrature.py quadrature.tar` generates a deterministic uncompressed tarball of the native exact study, CLI, tests, fixture and MIT license. It copies the original study modules unchanged, supplies only the existing rational type alias and module declarations, and keeps the exact locked arithmetic crate versions/checksums. No MPFR, browser, production expression engine, or adaptive quadrature code is bundled. A pinned Rust compiler and resolved arithmetic crate cache are still required.

Hosted acceptance extracts the archive outside the original checkout, independently verifies all file hashes, executes the actual tests and CLI with the original crate cache and networking disabled by Cargo's offline mode, then compares a third archive built from the relocated copy. The hard acceptance independently checks signed unequal-panel moments of the clustered 100-bit eight-node rule, including the precisely scaled first omitted degree. This is a bounded exact mathematical study, not a numerical error estimate.
