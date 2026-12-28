/* SPDX-License-Identifier: MIT — separate web settings page logic (plugin model v2 bridge only). */
(function () {
  'use strict';

  var bridge = window.devosd;
  var secretName = 'demo_token';

  function setNote(text, tone) {
    var el = document.getElementById('secret-note');
    el.textContent = text;
    el.className = 'notice' + (tone ? ' ' + tone : '');
  }

  function refreshSecret() {
    return bridge.secret.get(secretName).then(function (result) {
      document.getElementById('secret-status').textContent =
        result.value ? 'Configured' : 'Not configured';
    });
  }

  function refreshInfo() {
    return bridge.info().then(function (info) {
      document.getElementById('settings-json').textContent =
        JSON.stringify(info.settings || {}, null, 2);
    });
  }

  function init() {
    if (!bridge) {
      setNote('window.devosd is unavailable. Open this page from DevOsd.', 'crit');
      return;
    }
    refreshSecret().catch(function (err) {
      setNote('Secret read failed: ' + (err.message || err) + (err.code ? ' [' + err.code + ']' : ''), 'crit');
    });
    refreshInfo().catch(function (err) {
      setNote('plugin.info failed: ' + (err.message || err), 'crit');
    });

    document.getElementById('save-secret').addEventListener('click', function () {
      var input = document.getElementById('secret-input');
      var value = input.value;
      if (!value) {
        setNote('Enter a key value first.', 'warn');
        return;
      }
      bridge.secret.set(secretName, value).then(function () {
        input.value = '';
        setNote('Key saved in Windows Credential Manager.', 'ok');
        return refreshSecret();
      }).catch(function (err) {
        setNote('Save failed: ' + (err.message || err) + (err.code ? ' [' + err.code + ']' : ''), 'crit');
      });
    });

    document.getElementById('clear-secret').addEventListener('click', function () {
      bridge.secret.delete(secretName).then(function () {
        setNote('Key cleared.', 'ok');
        return refreshSecret();
      }).catch(function (err) {
        setNote('Clear failed: ' + (err.message || err), 'crit');
      });
    });

    document.getElementById('test-secret').addEventListener('click', function () {
      refreshSecret().then(function () {
        var status = document.getElementById('secret-status').textContent;
        setNote('Presence check: ' + status, status === 'Configured' ? 'ok' : 'warn');
        return bridge.log('info', 'secret presence check: ' + status);
      }).catch(function (err) {
        setNote('Check failed: ' + (err.message || err), 'crit');
      });
    });

    document.getElementById('close-settings').addEventListener('click', function () {
      window.close();
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
