'use strict';
// A link over the network checks that its other end is still there. A
// remote display whose machine went without a word (its power lost, asleep,
// out of the network's reach) says no goodbye, and a link nobody writes on
// stands for ever: the player listed such a remote as connected until its
// own restart, and counted a listener of Play here that went the same way
// for good (playhere.js). So the link asks the other end for a sign of life after
// AFTER_MS of silence and goes on asking; when the asks stay unanswered the
// link is over, and its end comes as the link's own 'error' and 'close'.
// This is TCP's own keepalive: the two systems ask and answer with nothing
// said on the channel, so a remote of any release is checked, and one that
// is only busy is never taken for gone. How often the system asks again and
// how many asks it makes are Node's to set, not the caller's: with Node 20
// on Linux the link is over a quarter of a minute after the remote's last
// word.
//
// One case stays the system's: a line written to a remote that went in the
// same seconds holds the asks back, and that link ends when the system gives
// up on the line itself.

const AFTER_MS = 5000;

// `conn` a net.Socket over TCP. True when the link asks from here on.
function watch(conn) {
  try {
    conn.setKeepAlive(true, AFTER_MS);
    return true;
  } catch (e) {
    return false;
  }
}

module.exports = { watch, AFTER_MS };
