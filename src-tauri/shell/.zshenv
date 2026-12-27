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
  typeset -gi _term_vlv_connections=0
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

  # Whether a session can share its connection with the file manager. Tunnels, sessions in the
  # background and the options that already manage a connection get the plain ssh.
  _term_vlv_shares() {
    emulate -L zsh
    [[ -t 0 && -t 1 && -d $TERM_VLV_MUX ]] || return 1
    local arg letters host skip only_names
    for arg; do
      if [[ -n $skip ]]; then
        skip=
      elif [[ $arg == -- && -z $only_names ]]; then
        only_names=1
      elif [[ $arg == -?* && -z $only_names ]]; then
        letters=${arg#-}
        while [[ -n $letters ]]; do
          case $letters[1] in
            [fNOSGQVMW]) return 1 ;;
            # They have a value: the rest of the word, or the next one.
            [BbcDEeFIiJLlmopPRw]) [[ -z ${letters[2,-1]} ]] && skip=1; break ;;
          esac
          letters=${letters[2,-1]}
        done
      elif [[ -n $host ]]; then
        # The command for the server starts here.
        break
      else
        host=$arg
      fi
    done
    return 0
  }

  # Each connection leaves its own socket in the folder of the pane, and the file manager goes
  # through it. When it ends, the app closes that one and no other.
  _term_vlv_ssh() {
    if (( ZSH_SUBSHELL )) || ! _term_vlv_shares "$@"; then
      command ssh "$@"
      return
    fi
    local number=$(( ++_term_vlv_connections ))
    builtin print -rN -- "$@" >$TERM_VLV_MUX/$number.args
    {
      command ssh -o ControlMaster=auto -o "ControlPath=$TERM_VLV_MUX/$number" -o ControlPersist=60 "$@"
    } always {
      _term_vlv_say left $number ""
    }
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
