# What cat runs

cat is a line editor and a prompt on top of a real fish. Fish executes your
commands, sources your `config.fish` and `conf.d` in fish's order, and loads
your universal variables and abbreviations itself. That is why a fish config
survives the switch intact.

## Engines

| Situation | Engine |
|---|---|
| Fed cat | fish (internal copy) |
| Starving cat | bash |
| Line starts with `fish!` | fish |
| Line starts with `bash!` | bash |
| Line looks like bash (loops, `[[`, `$(( ))`, backticks, `;;`) | bash |

When the bash bridge runs, the prompt gains no badge but the working
directory is carried across in both directions. Bytes typed while a
non-interactive command runs are buffered and handed to the next prompt, so
type-ahead is not lost. Interactive programs (vim, less, htop, ssh, tmux…)
get the keyboard live and Ctrl+C is always forwarded.

## Prompt

`fish_prompt` and `fish_right_prompt` from your config are rendered by a
short-lived fish each time. If neither exists, cat falls back to fish's
default shape. `Alt+P` cycles fish prompt → cat shortened path → full path →
fish prompt.

## Known differences

- A fish `bind` for exotic sequences may not reach cat's line editor; the
  common ones (arrows, Home/End, Delete, Ctrl+A/E/U/K/W) are implemented.
- `fish_prompt` is evaluated in a throwaway process, so side effects in the
  prompt function do not persist.
- `funced` edits functions, not cat.
- Universal variables are loaded by fish, and abbreviations from config,
  conf.d and `fish_variables` expand on space or Enter in cat's editor.
- Fish's own line editor still echoes injected input; cat strips that echo
  before it reaches the screen.

## Diagnostics

`cat cat` lists the rules. `:3` is always available for the code-health and
network side of the house.
