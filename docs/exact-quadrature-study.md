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
Next: independently verify exact moment and degree witnesses, expose
positivity and subdivision identities, and provide an offline source package.
