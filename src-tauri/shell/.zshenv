# Term vlv. The zsh of each pane reads this file first, because ZDOTDIR points to its folder.
# It puts ZDOTDIR back, so everything else is read from the user's own files, and leaves one
# function to run before the first prompt. Nothing in the user's files changes.

if [[ -n ${TERM_VLV_ZDOTDIR+x} ]]; then
  export ZDOTDIR=$TERM_VLV_ZDOTDIR
  unset TERM_VLV_ZDOTDIR
else
  unset ZDOTDIR
fi

if [[ -o interactive && -n $TERM_VLV_TOKEN ]]; then
  # Marks what the shell says, so the output of a program cannot pass for it.
  # It is not exported: programs started from here never see it.
  typeset -g _term_vlv_token=$TERM_VLV_TOKEN
  typeset -g _term_vlv_ran=
  unset TERM_VLV_TOKEN

  _term_vlv_say() {
    emulate -L zsh
    local text=$3
    text=${text//\\/\\\\}
    text=${text//$'\n'/\\n}
    text=${text//$'\t'/\\t}
    text=${text//[[:cntrl:]]/ }
    builtin printf '\e]7717;%s;%s;%s;%s\a' "$_term_vlv_token" "$1" "$2" "$text" >$TTY
  }

  _term_vlv_preexec() {
    # Empty when zsh was told not to remember the command.
    local hidden=0
    [[ -z $1 || $1 == [[:space:]]* ]] && hidden=1
    _term_vlv_ran=1
    _term_vlv_say start $hidden "${1:-$2}"
  }

  _term_vlv_precmd() {
    local code=$?
    if [[ -n $_term_vlv_ran ]]; then
      _term_vlv_ran=
      _term_vlv_say end $code "$PWD"
    else
      _term_vlv_say ready 0 "$PWD"
    fi
    return $code
  }

  # The first connection leaves a socket in the folder of the pane, and the file manager goes
  # through it. Only for sessions on the screen: scripts and pipes get the plain ssh.
  _term_vlv_ssh() {
    local arg
    if [[ ! -t 0 || ! -t 1 || ! -d $TERM_VLV_MUX ]]; then
      command ssh "$@"
      return
    fi
    for arg; do
      [[ $arg == -[OSGQVM]* ]] || continue
      command ssh "$@"
      return
    done
    builtin print -rN -- "$@" >$TERM_VLV_MUX/args
    command ssh -o ControlMaster=auto -o "ControlPath=$TERM_VLV_MUX/%C" -o ControlPersist=60 "$@"
  }

  _term_vlv_init() {
    local code=$?
    precmd_functions=(_term_vlv_precmd ${precmd_functions:#_term_vlv_init})
    preexec_functions+=(_term_vlv_preexec)
    # A function of the user with this name stays; its files panel will not open by itself.
    (( ${+functions[ssh]} )) || functions[ssh]='_term_vlv_ssh "$@"'
    unfunction _term_vlv_init
    _term_vlv_say ready 0 "$PWD"
    return $code
  }
  precmd_functions+=(_term_vlv_init)
fi

[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && builtin source ${ZDOTDIR:-$HOME}/.zshenv
