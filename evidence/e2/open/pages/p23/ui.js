var pages = ['status', 'wan', 'wlan', 'dhcp', 'sys'];
function el(i) { return document.getElementById(i); }
function init() {}
function go(p) {
  for (var i = 0; i < pages.length; i++) {
    el('p_' + pages[i]).style.display = pages[i] == p ? '' : 'none';
    el('m_' + pages[i]).className = pages[i] == p ? 'on' : '';
  }
  el('saved').style.display = 'none';
}
function done(t) { el('saved').innerHTML = t; el('saved').style.display = ''; }
function saveWlan() {
  var f = document.wlan;
  if (f.psk.value.length < 8 && f.sec.selectedIndex > 0) { done('<font color="#c00">The password is too short (8 to 63 characters).</font>'); return false; }
  done('Saving...');
  setTimeout(function () { done('Settings saved. The wireless network restarts now.'); }, 1200);
  return false;
}
function saveWan() { done('Saving...'); setTimeout(function () { done('Settings saved.'); }, 1200); return false; }
function help() { var h = el('helpbox'); h.style.display = h.style.display == 'none' ? '' : 'none'; }
function block(a) { a.parentNode.innerHTML = '<font color="#c00">blocked</font>'; return false; }
function reboot(b) { b.disabled = true; el('rb').innerHTML = 'The router is restarting. This takes about 90 seconds.'; }
