set -gx EDITOR nvim
set -gx PAGER less
set -gx PATH $HOME/.local/bin $PATH

if status is-interactive
    set -gx GREETING hello
    abbr -a gs 'git status'
end

function fish_greeting
    echo ready
end
