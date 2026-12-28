/* SPDX-License-Identifier: MIT — template web plugin separate settings page. */
(function () {
  'use strict';
  var bridge = window.devosd;

  function notice(text, tone) {
    var el = document.getElementById('notice');
    el.textContent = text;
    el.className = 'notice' + (tone ? ' ' + tone : '');
  }

  function refresh() {
    return bridge.secret.get('api_token').then(function (result) {
      document.getElementById('secret-status').textContent = result.value ? 'Configured' : 'Not configured';
    });
  }

  function start() {
    if (!bridge) {
      notice('window.devosd unavailable — open this settings page from DevOsd.', 'crit');
      return;
    }
    refresh().catch(function (err) {
      notice('Secret read failed: ' + (err.message || err), 'crit');
    });
    document.getElementById('save').addEventListener('click', function () {
      var input = document.getElementById('secret-input');
      if (!input.value) {
        notice('Enter a secret value first.', 'warn');
        return;
      }
      bridge.secret.set('api_token', input.value).then(function () {
        input.value = '';
        notice('Saved.', 'ok');
        return refresh();
      }).catch(function (err) {
        notice('Save failed: ' + (err.message || err) + (err.code ? ' [' + err.code + ']' : ''), 'crit');
      });
    });
    document.getElementById('clear').addEventListener('click', function () {
      bridge.secret.delete('api_token').then(function () {
        notice('Cleared.', 'ok');
        return refresh();
      }).catch(function (err) {
        notice('Clear failed: ' + (err.message || err), 'crit');
      });
    });
    document.getElementById('close').addEventListener('click', function () {
      window.close();
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start);
  } else {
    start();
  }
})();
