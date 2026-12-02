(function () {
  'use strict';

  var script =
    document.currentScript ||
    (function () {
      var scripts = document.querySelectorAll('script[data-widget-key]');
      return scripts.length ? scripts[scripts.length - 1] : null;
    })();

  if (!script) {
    return;
  }

  var widgetKey = script.getAttribute('data-widget-key') || '';
  if (!widgetKey) {
    console.warn('[QuickBit] missing data-widget-key');
    return;
  }

  var apiUrl = (script.getAttribute('data-api-url') || '').replace(/\/+$/, '');
  if (!apiUrl) {
    try {
      apiUrl = new URL(script.src, window.location.href).origin;
    } catch (error) {
      apiUrl = '';
    }
  }

  var requestedPosition = script.getAttribute('data-position') || 'right';

  var state = {
    verified: false,
    config: null,
    queue: loadQueue(),
    flushing: false,
    timer: null,
    open: false,
    anonId: getAnonymousId(),
    sessionId: getSessionId(),
    rage: { target: null, count: 0, first: 0 },
    shake: { x: null, direction: 0, changes: 0, first: 0, last: 0 }
  };

  var host;
  var root;
  var panel;
  var input;
  var status;
  var iris;
  var irisMessage;
  var irisOptions;

  function storageGet(storage, key) {
    try {
      return storage.getItem(key);
    } catch (error) {
      return null;
    }
  }

  function storageSet(storage, key, value) {
    try {
      storage.setItem(key, value);
    } catch (error) {
      /* storage may be disabled */
    }
  }

  function randomId() {
    if (window.crypto && window.crypto.randomUUID) {
      return window.crypto.randomUUID();
    }
    return 'qb-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 10);
  }

  function getAnonymousId() {
    var key = 'quickbit_anon_id';
    var value = storageGet(window.localStorage, key);
    if (!value) {
      value = randomId();
      storageSet(window.localStorage, key, value);
    }
    return value;
  }

  function getSessionId() {
    var key = 'quickbit_session_id';
    var value = storageGet(window.sessionStorage, key);
    if (!value) {
      value = randomId();
      storageSet(window.sessionStorage, key, value);
    }
    return value;
  }

  function loadQueue() {
    try {
      var raw = storageGet(window.localStorage, 'quickbit_queue');
      var parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed.slice(-50) : [];
    } catch (error) {
      return [];
    }
  }

  function saveQueue() {
    storageSet(window.localStorage, 'quickbit_queue', JSON.stringify(state.queue.slice(-50)));
  }

  function request(path, body) {
    return fetch(apiUrl + path, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Widget-Key': widgetKey
      },
      body: JSON.stringify(body || {}),
      keepalive: true
    }).then(function (response) {
      if (!response.ok) {
        throw new Error('HTTP ' + response.status);
      }
      return response.json();
    });
  }

  function verify() {
    request('/v1/widget/verify', { url: window.location.href })
      .then(function (data) {
        if (!data || !data.ok) {
          return;
        }
        state.verified = true;
        state.config = data;
        build(data);
        if (state.queue.length) {
          flushSoon();
        }
      })
      .catch(function (error) {
        console.warn('[QuickBit] verification failed', error);
      });
  }

  function build(data) {
    if (host) {
      return;
    }

    var widget = data.widget || {};
    var theme = widget.theme || {};
    var texts = widget.texts || {};
    var position = theme.position === 'left' ? 'left' : requestedPosition === 'left' ? 'left' : 'right';

    host = document.createElement('div');
    host.id = 'quickbit-widget-host';
    document.body.appendChild(host);

    var shadow = host.attachShadow({ mode: 'open' });

    var link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = apiUrl + '/widget.css';
    shadow.appendChild(link);

    root = document.createElement('div');
    root.className = 'qb-root qb-' + position;
    root.style.setProperty('--qb-accent', theme.accent || '#6d5efc');
    root.innerHTML =
      '<button class="qb-launcher" type="button" aria-label="Open feedback">' +
      '<span class="qb-launcher-mark" aria-hidden="true"></span>' +
      '<span class="qb-launcher-label"></span>' +
      '</button>' +
      '<section class="qb-panel" hidden aria-label="QuickBit feedback">' +
      '<header class="qb-header">' +
      '<div><strong class="qb-title"></strong><p class="qb-subtitle"></p></div>' +
      '<button class="qb-close" type="button" aria-label="Close">×</button>' +
      '</header>' +
      '<div class="qb-iris" hidden><p class="qb-iris-message"></p><div class="qb-options"></div></div>' +
      '<textarea class="qb-input" rows="4"></textarea>' +
      '<footer class="qb-actions"><span class="qb-status" role="status"></span>' +
      '<button class="qb-send" type="button"></button></footer>' +
      '</section>';

    shadow.appendChild(root);

    var launcher = root.querySelector('.qb-launcher');
    var launcherLabel = root.querySelector('.qb-launcher-label');
    var title = root.querySelector('.qb-title');
    var subtitle = root.querySelector('.qb-subtitle');
    var close = root.querySelector('.qb-close');
    var send = root.querySelector('.qb-send');

    launcherLabel.textContent = texts.launcher || 'Feedback';
    title.textContent = texts.title || 'QuickBit';
    subtitle.textContent = texts.subtitle || 'Tell us what went wrong';
    input = root.querySelector('.qb-input');
    input.placeholder = texts.placeholder || 'Describe what happened...';
    send.textContent = texts.send || 'Send feedback';
    status = root.querySelector('.qb-status');
    panel = root.querySelector('.qb-panel');
    iris = root.querySelector('.qb-iris');
    irisMessage = root.querySelector('.qb-iris-message');
    irisOptions = root.querySelector('.qb-options');

    if (theme.show_launcher === false) {
      launcher.hidden = true;
    }

    launcher.addEventListener('click', function () {
      openPanel();
    });

    close.addEventListener('click', function () {
      closePanel();
    });

    send.addEventListener('click', sendFeedback);

    input.addEventListener('keydown', function (event) {
      if ((event.metaKey || event.ctrlKey) && event.key === 'Enter') {
        sendFeedback();
      }
    });
  }

  function openPanel() {
    if (!panel) {
      return;
    }
    state.open = true;
    panel.hidden = false;
    root.classList.add('qb-open');
    if (input) {
      input.focus();
    }
  }

  function closePanel() {
    if (!panel) {
      return;
    }
    state.open = false;
    panel.hidden = true;
    root.classList.remove('qb-open');
  }

  function setStatus(text) {
    if (status) {
      status.textContent = text || '';
    }
  }

  function showIris(message, options, duration) {
    if (!iris || !irisMessage) {
      return;
    }
    openPanel();
    iris.hidden = false;
    irisMessage.textContent = message || '';
    irisOptions.innerHTML = '';

    (options || []).forEach(function (option) {
      var button = document.createElement('button');
      button.type = 'button';
      button.className = 'qb-option';
      button.textContent = option;
      button.addEventListener('click', function () {
        iris.hidden = true;
        if (input) {
          input.focus();
        }
      });
      irisOptions.appendChild(button);
    });

    if (duration && duration > 0) {
      window.setTimeout(function () {
        iris.hidden = true;
      }, duration);
    }
  }

  function sendFeedback() {
    if (!input) {
      return;
    }
    var message = input.value.trim();
    if (message.length < 3) {
      setStatus('Please add a little more detail.');
      return;
    }

    enqueue({ type: 'text_feedback', data: { message: message } });
    input.value = '';
    setStatus('Sending...');
    flushSoon();
  }

  function enqueue(event) {
    event.url = window.location.href;
    event.timestamp = Date.now();
    state.queue.push(event);
    if (state.queue.length > 50) {
      state.queue = state.queue.slice(-50);
    }
    saveQueue();
    flushSoon();
  }

  function flushSoon() {
    if (state.timer) {
      return;
    }
    state.timer = window.setTimeout(function () {
      state.timer = null;
      flush();
    }, 1200);
  }

  function flush() {
    if (state.flushing || !state.queue.length) {
      return;
    }

    state.flushing = true;
    var batch = state.queue.slice(0, 20);

    request('/v1/widget/events', {
      events: batch,
      session_id: state.sessionId,
      anonymous_id: state.anonId,
      url: window.location.href
    })
      .then(function (data) {
        state.queue = state.queue.slice(batch.length);
        saveQueue();
        state.flushing = false;

        if (data && data.widget && data.widget.show_iris) {
          showIris(data.widget.message, data.widget.options || [], data.widget.duration_ms || 0);
        } else if (batch.some(function (event) { return event.type === 'text_feedback'; })) {
          setStatus((state.config && state.config.widget && state.config.widget.texts && state.config.widget.texts.thanks) || 'Thanks!');
        }

        if (state.queue.length) {
          flushSoon();
        }
      })
      .catch(function () {
        state.flushing = false;
        setStatus('Saved locally — we will retry.');
        window.setTimeout(flush, 5000);
      });
  }

  function selectorOf(element) {
    if (!element || !element.tagName) {
      return '';
    }
    if (element.id) {
      return '#' + element.id;
    }
    var tag = element.tagName.toLowerCase();
    if (element.className && typeof element.className === 'string') {
      var first = element.className.trim().split(/\s+/)[0];
      if (first) {
        return tag + '.' + first;
      }
    }
    return tag;
  }

  window.addEventListener('error', function (event) {
    enqueue({
      type: 'error',
      data: {
        message: event.message || 'Unknown error',
        filename: event.filename || '',
        lineno: event.lineno || 0,
        colno: event.colno || 0,
        stack: event.error && event.error.stack ? String(event.error.stack).slice(0, 2000) : ''
      }
    });
  });

  window.addEventListener('unhandledrejection', function (event) {
    var reason = event.reason;
    enqueue({
      type: 'error',
      data: {
        message: (reason && reason.message) || String(reason || 'Unhandled rejection'),
        filename: '',
        lineno: 0,
        colno: 0,
        stack: reason && reason.stack ? String(reason.stack).slice(0, 2000) : ''
      }
    });
  });

  document.addEventListener(
    'click',
    function (event) {
      if (host && event.target === host) {
        return;
      }
      var now = Date.now();
      if (state.rage.target === event.target && now - state.rage.first < 1200) {
        state.rage.count += 1;
      } else {
        state.rage = { target: event.target, count: 1, first: now };
      }
      if (state.rage.count === 3) {
        enqueue({
          type: 'rage_click',
          data: { selector: selectorOf(event.target) }
        });
      }
    },
    true
  );

  document.addEventListener(
    'mousemove',
    function (event) {
      var now = Date.now();
      if (now - state.shake.last < 50) {
        return;
      }
      state.shake.last = now;
      if (state.shake.x === null) {
        state.shake.x = event.clientX;
        return;
      }
      var direction = event.clientX > state.shake.x ? 1 : -1;
      if (direction !== state.shake.direction) {
        if (!state.shake.first || now - state.shake.first > 700) {
          state.shake.first = now;
          state.shake.changes = 0;
        }
        state.shake.direction = direction;
        state.shake.changes += 1;
        if (state.shake.changes >= 6) {
          enqueue({ type: 'mouse_shake', data: {} });
          state.shake.changes = 0;
          state.shake.first = now;
        }
      }
      state.shake.x = event.clientX;
    },
    true
  );

  verify();
})();
