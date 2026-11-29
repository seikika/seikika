# Decision rule frozen before practice

Evaluate the actual module named on the command line against the supplied forward scan. Each arm receives a separate counting view of the same immutable ascending integer data, reused across that dataset's targets. Count every successfully retrieved source element from the first call to the last, including repeat visits and reads that populate a copy. Length queries and failed end-of-iteration probes retrieve zero elements. Compare the sum over the entire workload. Input construction and oracle lookups occur outside the views.

Qualify only if every returned insertion index agrees with bisect_left on the plain data and the module uses strictly fewer aggregate reads than the forward scan. A tie or a wrong answer fails. A completed negative decision exits zero. Failure to load the module or execute the experiment is an error.

Exercise empty and singleton arrays, constant arrays, negative values, gaps and runs of unequal length. For the larger datasets use 16,384 and 65,537 elements, sorted with duplicates and gaps, and query hits and misses at ranks spaced across both datasets, including both ends and out-of-range targets. Compare exactly the same ordered queries and values for both implementations.

A win supports adoption for source reads on these cases. A loss gives no basis here to adopt under this criterion. Timing, memory, all-input correctness, worst-case complexity, other input types and production query frequencies are outside scope. The open practice controls should accept partition search, reject an arbitrary equal position and reject a forward scan. Retain the pre-repair receipt and repeat with the same practice inputs after repair.
