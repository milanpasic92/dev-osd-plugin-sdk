/* SPDX-License-Identifier: MIT — template web plugin main panel. */
(function () {
  'use strict';
  var bridge = window.devosd;
  var key = 'template-counter';

  function notice(text, tone) {
    var el = document.getElementById('notice');
    el.textContent = text;
    el.className = 'notice' + (tone ? ' ' + tone : '');
  }

  function start() {
    if (!bridge) {
      notice('window.devosd unavailable — open this plugin inside DevOsd.', 'crit');
      return;
    }
    bridge.info().then(function (info) {
      document.getElementById('title').textContent = info.name + ' v' + info.version;
      document.getElementById('greeting').textContent =
        (info.settings && info.settings.greeting) || '';
      return bridge.storage.get(key);
    }).then(function (result) {
      document.getElementById('counter').textContent =
        typeof result.value === 'number' ? String(result.value) : '0';
      return bridge.secret.get('api_token');
    }).then(function (result) {
      document.getElementById('secret-status').textContent =
        result.value ? 'Configured' : 'Not configured';
    }).catch(function (err) {
      notice('Bridge error: ' + (err.message || err) + (err.code ? ' [' + err.code + ']' : ''), 'crit');
    });

    document.getElementById('bump').addEventListener('click', function () {
      var next = (Number(document.getElementById('counter').textContent) || 0) + 1;
      bridge.storage.set(key, next).then(function () {
        document.getElementById('counter').textContent = String(next);
        return bridge.log('debug', 'counter=' + next);
      }).catch(function (err) {
        notice('Storage error: ' + (err.message || err), 'crit');
      });
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start);
  } else {
    start();
  }
})();
