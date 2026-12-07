# Dependency graph analysis

Analyse a directed graph of `nodes` vertices numbered `0 .. nodes-1`. An edge `[a, b]` means a must come before b. Edges may repeat and a vertex may have an edge to itself.

Input: `{"nodes": 4, "edges": [[0, 1], [1, 2], [2, 1], [3, 3]]}`

Output:

- `has_cycle`: whether any directed cycle exists (an edge from a vertex to itself is a cycle);
- `cycle_nodes`: every vertex that lies on at least one directed cycle, ascending;
- `order`: if there is no cycle, an ordering of all vertices in which every edge points forward; whenever several vertices could come next, the smallest number comes first. If there is a cycle, `null`.

Example output: `{"has_cycle": true, "cycle_nodes": [1, 2, 3], "order": null}`

The graph may have up to 50,000 vertices and 200,000 edges; a solution must not rely on deep recursion.

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.
