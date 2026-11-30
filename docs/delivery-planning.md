The general delivery planning lifecycle is as follows...

1. Review the semdif produced for TestCode and identify generic line (`line-added`, `line-removed` and `line-modified`) changes in dialect-specific files that are not flagged as whitespace or comments
2. Migrate one or more of these to new semantic change records
3. Review the PR for the previous step for new scenarios not covered by the TestCode example and add them
4. Repeat from step 1

If there are no generic line changes in the TestCode, and the most recent PR didn't identify any, look at previous project PRs, or at PRs for other projects.