# Loaded by the shells of Term vlv. Each pane has its own TERM_VLV_MUX folder.
# The first connection leaves a socket there, and the file manager goes through it.
ssh() {
  command ssh \
    -o ControlMaster=auto \
    -o "ControlPath=$TERM_VLV_MUX/%C" \
    -o "ControlPersist=${TERM_VLV_PERSIST:-60}" \
    "$@"
}
