// Popovers that are open right now. A dialog asks this before closing on
// Escape, so that Escape closes the popover inside it and not the dialog.

let openPopovers = 0

export function popoverOpened(): () => void {
  openPopovers += 1
  let closed = false
  return () => {
    if (closed) return
    closed = true
    openPopovers -= 1
  }
}

export function isPopoverOpen(): boolean {
  return openPopovers > 0
}
