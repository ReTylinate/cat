pub const HELP: &str = r#" /\_/\
( o.o )  cat — The con-cat-enated shell
 > ^ <

A Fish-inspired interactive shell with Bash compatibility,
ergonomic command-line features, and an unhealthy amount
of feline personality.

USAGE:
  cat [OPTIONS]
  cat [COMMAND]

SHELL FEATURES:
  Fish ergonomics          Autosuggestions, interactive
                           conveniences, and a comfortable
                           command-line experience.

  Bash compatibility       Bash pastes are detected and run by a
                           bash bridge. Force either side with
                           `bash!` and `fish!`.

  :3 integration           Built-in access to the :3 command
                           suite. Diagnostics, network testing,
                           and terminal chaos included.

  Prompt customization     Switch between shortened and full
                           directory paths on the fly.

KEYBINDS:
  Alt+P                    Cycle the prompt: fish prompt,
                           shortened path, full path.

FISH:
  cat hunts every fish it can see. Two fish in one cat is
  fatal and erases both of them; the cat wakes up starving.

  cat --install-fish VER   Install that exact fish from the Arch
  cat -if VER              archive and eat it. No countdown.
                           While fed, this crashes the cat.

  cat --fish-list          Versions left on disk.
  cat --fish-use VER       Feed the cat that version (same crash
                           rule while fed).
  cat --fish-remove VER    Delete a stored version.

  cat --restore-fish       Put the eaten fish back on PATH, leave
                           cat as your shell. The next launch
                           hunts and eats it again.

  cat --uninstall          Give fish and configs back, then delete
                           cat. Restores only what existed before.

  cat --hunt               Play the hunt once, now.

  A fish installed with pacman is hunted on the next launch.
  A cat that launches starving twice forgets how to hunt and
  must be fed with -if from then on. A third starving launch
  and cat gives up, restores fish, and uninstalls itself.

  Eat two fish at once and cat crashes, also uninstalling
  itself on the way down.

  Both exits only put fish and configs back if they were
  there when cat first arrived.

  Fish lives in ~/.config/cat/stomach. Uninstalling cat gives
  it back.

SPECIAL COMMANDS:
  cat cat                   Display shell version, lore,
                            and quick tips.

  :3                        Run code health diagnostics
                            on the current directory.

  :3 (file)                 Run code health diagnostics
                            on a specified file.

  :3 -ul (file)             Run dramatic code health diagnostics
                            on a specified file.

  :3 --tree                 Display directory tree with
                            code health badges.

  :3 -c (URL)               Test connectivity to a specific
                            domain and no other.

  :3 -c -ul (URL)           Test a specific domain's connectivity
                            and display a network-scaled ASCII cat.

  :3 --help                 Display the :3 command help.

SHELL QUIRKS:
  Idle Nap                  Leave the prompt untouched too long
                            and cat will curl up and sleep.

  Shutdown Sprint           Attempt to power off or exit.
                            Cat violently objects and bolts
                            off-screen.

  Fish Hunter               On a launch with a fish outside, cat
                            stalks it for 10 seconds before
                            attempting to eat it.

                            Press Ctrl+C to spare fish.

RECOVERY:
  Uninstalling cat restores fish and its configurations, but only
  if they were here before cat arrived.

  Fish configurations and the fish binary can be retrieved
  from:

    ~/.config/cat/stomach

  WARNING:
    Do not launch cat again if you intend to keep your
    recovered fish installation.

OPTIONS:
  -if, --install-fish VER   Feed the cat an exact fish version.
  --fish-list               List stored versions.
  --fish-use VER            Feed a stored version.
  --fish-remove VER         Remove a stored version.
  --restore-fish            Give the eaten fish back.
  --hunt                    Hunt once.
  --no-chsh                 Do not touch your login shell.
  --no-hunter               Eat silently.

  cat --help                The real cat's help.
  cat --version             The real cat's version.

EXIT STATUS:
  0                         Cat is satisfied.
  Non-zero                  Cat is displeased.
  139                       Cat ate two fish.

Thank you for choosing cat.
Your fish is our fish.
"#;

pub const VERSION: &str = concat!("cat ", env!("CARGO_PKG_VERSION"));
