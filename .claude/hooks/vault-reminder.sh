#!/usr/bin/env bash
# PostToolUse hook: after web research, remind Claude to record findings in the
# knowledge vault (see CLAUDE.md and knowledge/README.md).
#
# Fires for WebSearch and WebFetch, and for Agent calls that run a research
# subagent (web-fetch, general-purpose, or no type given, which means
# general-purpose). Other Agent calls (Explore, Plan, ...) stay silent.
# Uses only bash and grep, so it needs no jq.

input=$(cat)

if printf '%s' "$input" | command grep -Eq '"tool_name" *: *"(Agent|Task)"'; then
  if printf '%s' "$input" | command grep -Eq '"subagent_type" *: *"' &&
     ! printf '%s' "$input" | command grep -Eq '"subagent_type" *: *"(web-fetch|general-purpose)"'; then
    exit 0
  fi
fi

msg='Knowledge vault reminder (CLAUDE.md): this call was research. Before you finish the task, write what you learned into knowledge/ as described in knowledge/README.md: update or create the note, give every fact a source, date and confidence, record dead ends, and update the index. Review the whole note you edit: fix outdated facts and condense it if it has grown too long or detailed. Check the vault before searching further. The repository goes public: never write sensitive information into the vault (business strategy or figures, legal or trademark analysis, personal data, anything derived from private songs or recordings, credentials). If you are a subagent, do not write to the vault; put sources and dates in your report so the main session can.'

printf '{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"%s"}}\n' "$msg"
