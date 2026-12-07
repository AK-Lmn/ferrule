# Plan Like a Senior Full-Stack Developer

Kim's standing planning method for builds (set 18-19 Nov 2026). Apply this before building, not after.

## The 8 steps

1. **Understand the problem, not the feature.**
   Who is it for, what does "done" look like, and what is explicitly out of scope.

2. **List constraints before picking a stack.**
   Budget, timeline, team, users, privacy/security, and non-functional needs like offline use and fast on cheap phones.

3. **Design the data first.**
   Entities, relationships, and schema before any UI.

4. **Sketch flows, not just screens.**
   Include loading, empty, and error states.

5. **Pick architecture and write down the tradeoffs.**
   ADR-style: what you chose, what you gave up, and why.

6. **De-risk unknowns with small spikes first.**
   A quick experiment before committing to the risky part.

7. **Break work into vertical end-to-end slices, MVP first.**
   Each slice works all the way through, smallest useful version first.

8. **Plan quality in.**
   Testing, deploys, and knowing when it breaks.

## How it was used

The Ferrule (originally "Global Skills Manager") SDD and TDD (Dec 2026) follow this method: problem and scope up front, constraints listed, data model before UI, flows sketched, architecture with tradeoffs, risks flagged as spikes, milestones as vertical slices, testing planned in.