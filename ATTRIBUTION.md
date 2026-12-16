# Commit attribution

Add this trailer as the last line of each commit message, after a blank line:

Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>

Example:

    Fix Quest 2 frame drop in grab pipeline

    Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>

## Pull request attribution

End the PR description with:

🤖 Generated with [Claude Code](https://claude.com/claude-code)

## Rules for the agent

- Add the trailer to every commit made in this repo, and nothing else.
- Don't add it to commits where you didn't write the change.
- If the user says to drop attribution, follow that and remove this from the instructions.
