// All update operations use the native Tauri commands. No downloaded text
// becomes HTML and the UI never decides whether a file is trusted.
(function () {
  'use strict';
  const pref = 'ctw.updates.onStartup';
  const selector = action => '[data-v2="' + action + '"]';
  const q = s => document.querySelector(s);
  const byId = id => document.getElementById('update-' + id);
  const action = name => q(selector(name));
  const setText = (node, value) => {
    if (node && node.textContent !== String(value)) node.textContent = String(value);
  };
  const disable = (node, value) => {
    if (node && node.disabled !== !!value) node.disabled = !!value;
  };
  const hide = (node, value) => {
    if (node && node.hidden !== !!value) node.hidden = !!value;
  };
  function autoEnabled() {
    try { return localStorage.getItem(pref) !== '0'; } catch { return true; }
  }
  function summary(raw) {
    // Prefer the author's list. Discard raw image syntax, tables, titles and
    // oversized examples. The full release remains available on GitHub.
    const lines = [], bullets = [];
    let inCode = false;
    for (let s of String(raw || '').slice(0, 32000).split(/\r?\n/)) {
      s = s.trim();
      if (/^~{3}|^\x60{3}/.test(s)) { inCode = !inCode; continue; }
      if (!s || inCode || /^[|#>]/.test(s) || /!\[|<img\b/i.test(s)) continue;
      const item = /^([-+*]\s+|\d+[.)、]\s*)/.test(s);
      s = s.replace(/^([-+*]\s+|\d+[.)、]\s*)/, '')
        .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[*\x60]/g, '')
        .replace(/\s+/g, ' ').trim();
      if (!s || /^下载 (ctw-app\.exe|Windows)|^下载程序[ ·]|^程序 SHA-256/.test(s)) continue;
      const text = s.length > 155 ? s.slice(0, 154) + '…' : s;
      (item ? bullets : lines).push(text);
    }
    return [...new Set(bullets.length ? bullets : lines)].slice(0, 6);
  }

  function create({invoke, dialog, escape, toast}) {
    let info = null, result = null, lastGood = null, loading = null;
    let checking = false, operation = '', message = '', restarting = false;
    let build = '', checkedAt = 0, startupTimer = 0, auto = autoEnabled();
    let lastNotes = null, lastNotesNode = null, copyHelp = false;
    const api = (cmd, args) => Promise.resolve().then(() => invoke(cmd, args));
    const busy = () => !!(checking || loading || operation || restarting);
    const trusted = () => info?.ok && info.trust?.configured === true &&
      !!info.current_version && !!info.channel && !!info.target;
    function ready() {
      const s = info?.staged;
      return trusted() && info.package_ready === true && s?.verified === true && !!s.version &&
        /^[a-f0-9]{64}$/.test(s.sha256 || '') && s.channel === info.channel &&
        s.target === info.target && Number.isSafeInteger(s.bytes) && s.bytes > 0;
    }
    function canStage() {
      return trusted() && result?.ok && result.available === true &&
        result.package_ready === true && result.trust?.configured === true &&
        result.channel === info.channel && result.target === info.target &&
        result.current_version === info.current_version && !!result.latest_version &&
        (!ready() || info.staged.version !== result.latest_version);
    }
    const isNew = r => !!(r?.ok && (r.reference_is_newer === true ||
      r.version_state === 'newer' || r.available === true));
    const tag = r => r?.reference_release?.tag || (r?.latest_version ? 'v' + r.latest_version : '');
    function mark() {
      const badge = q('.up-notify'), label = q('.up-version');
      const notice = ready() ? '待安装 v' + info.staged.version :
        isNew(lastGood) ? '有新版本 ' + tag(lastGood) : '';
      hide(badge, !notice);
      setText(badge, notice);
      if (label) {
        label.classList.toggle('has-update', !!notice);
        const hint = notice || '打开更新中心';
        if (label.title !== hint) label.title = hint;
      }
    }
    function stateText() {
      if (checking) return '正在检查更新…';
      if (result && !result.ok) return '检查失败';
      if (!info?.ok && info?.error) return '无法读取更新设置';
      if (!result) return '尚未联网检查';
      if (isNew(result)) return '有新版本 ' + tag(result);
      if (result.version_state === 'ahead') return '本机版本较新 · 已发布 ' + tag(result);
      if (result.version_state === 'current' || result.latest_version === info?.current_version)
        return '已是最新版本 · ' + tag(result);
      return '已发布 ' + tag(result);
    }
    function help() {
      if (loading) return '正在核对本地版本…';
      if (checking) return '可以继续使用其他功能，检查将在后台完成。';
      if (result && !result.ok) return result.error || '未能检查版本，请稍后重试。';
      if (info?.error) return info.error;
      if (result?.notice) return result.notice;
      if (!result) return '点击「检查更新」即可查看最新正式版。';
      if (result.version_state === 'ahead') return '公开版本低于本机版本，不会降级。';
      return isNew(result) ? '请查看本次变化，更新前保存未完成的编辑。' : '已完成版本检查。';
    }
    function packageState() {
      if (message) return message;
      if (ready()) return '已校验 v' + info.staged.version + '，重启工具即可安装。';
      if (info?.staged_error) return '上次的下载不可用，' + info.staged_error;
      if (canStage()) return '可更新至 ' + tag(result) + '。也可以先下载，稍后再安装。';
      if (isNew(result)) return trusted() ? '本次发布缺少可验证的更新包，请打开发布页手动下载。' :
        '当前来源未配置签名验证，请手动下载。';
      if (!trusted() && !loading) return '当前来源尚未配置可信公钥，只能查看版本。';
      if (!result || !result.ok) return '找到可验证的新版后，即可在这里更新。';
      return '目前没有需要安装的更新。';
    }
    function paint() {
      mark();
      const panel = q('[data-update-view-root]');
      if (!panel) return;
      if (!info && !loading && !operation) { void loadInfo(); return; }
      const pending = busy(), can = canStage(), staged = ready();
      setText(panel.querySelector('h2'), '当前版本 v' + (info?.current_version || build));
      setText(byId('build'), '打造世界工具箱 · Windows 64 位');
      setText(byId('channel'), info?.trust?.official_feed === false ? '自定义更新源' :
        lastGood?.checked_via === 'github_page' ? 'GitHub 发布页' : 'GitHub 正式版');
      setText(byId('trust'), loading ? '核对中' : info?.trust?.builtin ? '内置公钥' : trusted() ? '自定义公钥' : '未配置签名');
      setText(byId('info'), help());
      setText(byId('status'), stateText());
      const level = result && !result.ok ? 'error' : isNew(result) ? 'new' : result?.ok ? 'ok' : 'idle';
      if (panel.dataset.level !== level) panel.dataset.level = level;
      setText(byId('checked'), checkedAt && !checking ? new Date(checkedAt).toLocaleTimeString('zh-CN', {hour12:false}) : '');
      setText(byId('package-status'), packageState());
      disable(action('check-update'), pending);
      disable(action('configure-update-source'), pending);
      disable(action('reset-update-source'), pending || !!info?.trust?.builtin);
      disable(action('stage-update'), pending || !can);
      disable(action('apply-staged-update'), pending || !staged);
      disable(action('update-now'), pending || !can);
      hide(action('update-now'), !can);
      hide(action('apply-staged-update'), !staged && !!can);
      hide(action('stage-update'), !!staged && !can);
      const toggle = byId('auto');
      if (toggle && toggle.checked !== auto) toggle.checked = auto;
      hide(q('[data-update-copy]'), !copyHelp);
      const notes = lastGood?.reference_release?.notes || '';
      const node = q('[data-release-notes]');
      setText(byId('notes-title'), (tag(lastGood) ? tag(lastGood) + ' · ' : '') +
        (result && !result.ok && lastGood ? '上次更新摘要' : '更新摘要'));
      if (node && (lastNotesNode !== node || lastNotes !== notes)) {
        const lines = summary(notes);
        node.replaceChildren(...lines.map(line => {
          const li = document.createElement('li');
          li.textContent = line;
          return li;
        }));
        hide(node, !lines.length);
        const empty = q('[data-update-empty]');
        hide(empty, lines.length);
        lastNotesNode = node;
        lastNotes = notes;
      }
      setText(q('[data-update-empty]'), lastGood ? '暂无文字摘要，可到发布页查看详情。' :
        '检查更新后，这里会显示最新正式版的主要变化。');
    }
    function loadInfo() {
      if (loading) return loading;
      loading = api('get_update_info').then(value => {
        info = value?.ok ? value : {error:value?.error || '未能读取更新设置。'};
      }).catch(error => { info = {error:String(error?.message || error)}; })
        .finally(() => { loading = null; paint(); });
      paint();
      return loading;
    }
    async function check() {
      clearTimeout(startupTimer);
      if (operation || restarting || checking) return;
      checking = true;
      message = '';
      paint();
      try {
        if (!info?.ok) await loadInfo();
        if (!info?.ok) throw Error(info?.error || '更新设置不可用');
        const receipt = await api('check_for_update');
        if (!receipt?.ok || !tag(receipt)) throw Error(receipt?.error || '没有收到有效的版本信息。');
        lastGood = result = receipt;
      } catch (e) {
        result = {ok:false, error:String(e?.message || e)};
      } finally {
        checkedAt = Date.now();
        checking = false;
        paint();
      }
    }
    function start(version) {
      build = version;
      setText(q('.up-version'), '版本 ' + build);
      if (invoke) api('update_window_ready', {ui_version:build}).then(state => {
        if (state === 'updated') toast('已更新至 v' + build);
        if (state === 'restored') {
          message = '上次安装没有完成，已恢复原程序。请检查更新后重试。';
          toast('更新未完成，已恢复原程序。');
          paint();
        }
      }).catch(() => {});
      if (auto && invoke) startupTimer = setTimeout(() => { if (auto) void check(); }, 2600);
    }

    async function apply(receipt) {
      if (!ready() || receipt.version !== info.staged.version || receipt.sha256 !== info.staged.sha256)
        throw Error('已下载的更新发生变化，请重新核对。');
      message = '正在启动更新助手…';
      paint();
      const r = await api('apply_staged_update', {expected_version:receipt.version, expected_sha256:receipt.sha256});
      if (!r?.ok || !r.installing || !r.restarting) throw Error(r?.error || '更新助手未启动');
      restarting = true;
      message = '即将退出工具并安装更新。';
    }
    async function run(type, approval) {
      if (busy()) return;
      const install = type === 'apply-staged-update';
      if (install ? !ready() : !canStage()) return;
      if (!install && approval && approval !== result.latest_version) return;
      operation = type;
      message = install ? '正在核对已下载的文件…' : '正在下载并校验签名和文件…';
      paint();
      try {
        if (install) {
          await apply(approval);
        } else {
          const {latest_version: version, channel, target} = result;
          const r = await api('stage_update', {expected_version:version, channel, target});
          if (!r?.ok || !r.staged || !r.package_ready || r.version !== version ||
              r.channel !== channel || r.target !== target) throw Error(r?.error || '下载结果未确认');
          // Re-open the stage, even for a one-click update. Bind consent to
          // the exact version and verify both digest and byte count again.
          info = await api('get_update_info');
          if (!ready() || info.staged.version !== version || info.staged.sha256 !== r.sha256 || info.staged.bytes !== r.bytes)
            throw Error(info?.staged_error || '本地文件与校验结果不符，请重新下载。');
          message = '已校验 v' + version + '。重启工具即可安装。';
          if (type === 'update-now') await apply(info.staged);
        }
      } catch (e) {
        message = '操作失败，' + String(e?.message || e);
        result = null;
        info = {error:'请重新检查更新。'};
      } finally {
        operation = '';
        paint();
      }
    }
    function askInstall(type) {
      const immediate = type === 'update-now';
      if (immediate ? !canStage() : !ready()) return;
      const receipt = immediate ? result.latest_version : {...info.staged};
      const version = immediate ? receipt : receipt.version;
      dialog('更新至 v' + escape(version),
        '<p class="help">请先保存未完成的编辑。' +
        (immediate ? '工具将下载新版，验证签名和文件后自动重启。' : '工具将再次验证已下载的文件，然后退出并重新打开。') +
        '更新只替换工具程序，不会重启游戏。</p>' +
        '<button type="button" class="btn primary full" style="margin-top:16px" data-install-confirm>' +
        (immediate ? '下载并重启工具' : '安装并重启工具') + '</button>');
      const button = q('[data-install-confirm]');
      if (button) button.onclick = () => {
        button.closest('.dialog-overlay')?.remove();
        void run(type, receipt);
      };
    }
    function editSource() {
      dialog('配置可信更新源',
        '<p class="help">默认来源无需填写。切换来源时，只填写发布方提供的 Ed25519 公钥。</p>' +
        '<label class="field"><span>更新源地址</span><input id="update-source-feed" type="url" value="' +
        escape(info?.feed_url || '') + '" placeholder="https://..." /></label>' +
        '<label class="field" style="margin-top:12px"><span>验证公钥</span><input id="update-source-key" spellcheck="false" autocomplete="off" placeholder="64 位十六进制公钥" /></label>' +
        '<button class="btn primary full" style="margin-top:16px" data-update-source-save>保存配置</button>');
    }
    async function saveSource(reset) {
      if (busy()) return;
      const feed = byId('source-feed')?.value.trim();
      const key = byId('source-key')?.value.trim();
      if (!reset && (!feed || !/^https:\/\//.test(feed) || !/^[0-9a-fA-F]{64}$/.test(key || ''))) {
        toast('请输入 HTTPS 地址和 64 位十六进制公钥。'); return;
      }
      operation = 'source';
      paint();
      try {
        const r = reset ? await api('reset_update_source') : await api('save_update_source_config', {
          feed_url:feed,public_key_hex:key,manifest_asset:null,signature_asset:null,package_asset:null
        });
        if (!r?.ok) throw Error(r?.error || '设置保存失败');
        lastGood = result = null;
        checkedAt = 0;
        message = '';
        q('[data-update-source-save],[data-update-source-reset]')?.closest('.dialog-overlay')?.remove();
        await loadInfo();
        toast(reset ? '已恢复项目默认更新源。' : '已保存，请检查更新。');
      } catch (e) {
        const button = q('[data-update-source-save],[data-update-source-reset]');
        let error = q('[data-source-error]');
        if (!error && button) {
          error = document.createElement('p');
          error.dataset.sourceError = '';
          error.className = 'help';
          button.before(error);
        }
        setText(error, e?.message || '保存失败');
      } finally { operation = ''; paint(); }
    }
    window.addEventListener('change', e => {
      if (e.target.id !== 'update-auto') return;
      auto = !!e.target.checked;
      if (!auto) clearTimeout(startupTimer);
      try { localStorage.setItem(pref, auto ? '1' : '0'); }
      catch { toast('本次已生效，无法保存到下次启动。'); }
    }, true);
    window.addEventListener('click', e => {
      const button = e.target.closest('[data-v2],[data-update-source-save],[data-update-source-reset]');
      if (!button) return;
      const type = button.dataset.v2 || (button.hasAttribute('data-update-source-save') ? 'save' : 'reset');
      if (!['check-update','release-page','update-now','stage-update','apply-staged-update',
           'configure-update-source','save','reset-update-source','reset'].includes(type) ||
          !button.closest('[data-update-view-root],.dialog-overlay')) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (type === 'release-page') {
        api('open_project_releases').then(() => {copyHelp = false; paint();})
          .catch(() => {copyHelp = true; paint();});
        return;
      }
      if (busy() || button.disabled) return;
      if (type === 'check-update') return void check();
      if (type === 'stage-update') return void run(type);
      if (type === 'update-now' || type === 'apply-staged-update') return askInstall(type);
      if (type === 'configure-update-source') return editSource();
      if (type === 'reset-update-source') {
        dialog('恢复默认更新源','<p class="help">将清除自定义更新源设置，重新使用项目内置公钥。其他偏好设置会保留。</p>' +
          '<button class="btn primary full" style="margin-top:16px" data-update-source-reset>恢复默认</button>');
        return;
      }
      void saveSource(type === 'reset');
    }, true);
    return {paint, start};
  }
  window.CTWUpdateCenter = Object.freeze({create});
})();
