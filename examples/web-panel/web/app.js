/* SPDX-License-Identifier: MIT — main web panel logic (plugin model v2 bridge only). */
(function () {
  'use strict';

  var bridge = window.devosd;
  var counterKey = 'demo-counter';

  function setStatus(text, tone) {
    var el = document.getElementById('bridge-status');
    el.textContent = text;
    el.className = 'notice' + (tone ? ' ' + tone : '');
  }

  function showError(err) {
    var message = err && err.message ? err.message : String(err);
    var code = err && err.code ? ' [' + err.code + ']' : '';
    setStatus('Bridge error: ' + message + code, 'crit');
  }

  function updateSecretStatus() {
    var status = document.getElementById('secret-status');
    return bridge.secret.get('demo_token').then(function (result) {
      status.textContent = result.value ? 'Configured (demo_token is stored)' : 'Not configured';
    });
  }

  function init() {
    if (!bridge) {
      setStatus('window.devosd is unavailable. Open this page inside DevOsd.', 'crit');
      return;
    }
    bridge.info().then(function (info) {
      document.getElementById('title').textContent = info.name + ' v' + info.version;
      var greeting = (info.settings && info.settings.greeting) || 'Hello from a web plugin';
      document.getElementById('greeting').textContent = greeting;
      updateSecretStatus();
      bridge.log('info', 'web-panel loaded ' + info.id + ' ' + info.version);
      return bridge.storage.get(counterKey);
    }).then(function (result) {
      var count = typeof result.value === 'number' ? result.value : 0;
      document.getElementById('counter').textContent = String(count);
    }).catch(showError);

    document.getElementById('increment').addEventListener('click', function () {
      var current = Number(document.getElementById('counter').textContent) || 0;
      var next = current + 1;
      bridge.storage.set(counterKey, next).then(function () {
        document.getElementById('counter').textContent = String(next);
        return bridge.log('debug', 'counter set to ' + next);
      }).catch(showError);
    });

    document.getElementById('clear-cache').addEventListener('click', function () {
      bridge.storage.remove(counterKey).then(function (result) {
        document.getElementById('counter').textContent = '0';
        document.getElementById('footer-status').textContent =
          result.removed ? 'Storage key removed' : 'Nothing to remove';
      }).catch(showError);
    });

    document.getElementById('external-link').addEventListener('click', function (event) {
      event.preventDefault();
      var url = event.currentTarget.getAttribute('data-external');
      if (typeof bridge.openExternal === 'function') {
        bridge.openExternal(url).catch(function (err) {
          setStatus('Could not open external link: ' + (err.message || url) + ' — ' + url, 'warn');
        });
      } else {
        setStatus('Host does not implement open_external. URL: ' + url, 'warn');
      }
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
