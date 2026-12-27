// Steam 27594712. Only navigation and resident rows are clicked.
(() => {
  'use strict';
  if (window !== window.top) return;

  const build = 27594712;
  const stats = ['workers_recorded', 'monsters_recorded', 'workers_killed', 'monsters_killed'];
  const result = {ok: false, checks: 0, personalChecked: 0};
  const q = selector => document.querySelector(selector);
  const all = selector => Array.from(document.querySelectorAll(selector));
  const text = el => el?.textContent.trim();
  const visible = el => !!el && !el.closest('[hidden]') && el.getClientRects().length > 0 &&
    getComputedStyle(el).visibility === 'visible';
  const validCount = n => Number.isSafeInteger(n) && n >= 0;
  const shown = n => n == null ? '—' : String(n);
  const check = (ok, label) => {
    if (!ok) throw Error(label);
    result.checks++;
  };

  async function wait(ready, label) {
    const deadline = performance.now() + 16000;
    while (!ready()) {
      if (performance.now() > deadline) throw Error(label + ' ' + (text(q('#director-event-detail')) || ''));
      await new Promise(resolve => setTimeout(resolve, 70));
    }
  }

  async function inspectWaves(invoke) {
    q('#navigation button[data-page="world"]').click();
    const director = '.secondary-nav button[data-go="world"][data-view="director"]';
    await wait(() => visible(q(director)), '找不到红门事件导演导航');
    q(director).click();
    await wait(() => visible(q('#director-stats')) &&
      ['已启用', '未启用'].includes(text(q('#director-enabled'))), '波次记录未就绪');

    const field = key => q('#director-stats [data-wave-stat="' + key + '"]');
    check(stats.every(key => visible(field(key))), '波次统计栏不完整');
    const end = q('#director-end button[data-v2="end-wave"]');
    result.endVisible = visible(q('#director-end')) && visible(end);
    check(result.endVisible && /结束.*整场/.test(text(end)), '未显示结束整场入口');
    result.endDisabled = end.disabled;

    // Death counts may change between the page read and the independent query.
    // Require one complete matching sample, never a mix of different waves.
    let wave, world;
    for (let attempt = 0; attempt < 3; attempt++) {
      if (attempt) await window.CTWLive.refresh();
      wave = await invoke('get_monster_portal_event_state', {});
      const detail = wave?.detail;
      check(wave?.ok && wave.read_only === true && wave.pid === result.pid && detail?.build === build &&
        /^[0-9a-f]{64}$/.test(wave.world_session) && (!world || world === wave.world_session),
        wave?.error || '波次来源或本局身份不一致');
      world = wave.world_session;
      const counts = detail.counters;
      check(counts && stats.every(key => counts[key] === null || validCount(counts[key])),
        '波次查询未返回四项有效统计');
      if (text(q('#director-event-state')) === wave.state &&
          stats.every(key => text(field(key)) === shown(counts[key]))) break;
    }
    const detail = wave.detail;
    result.wave = wave.state;
    result.entities = detail.wave_count;
    if (detail.state === 0 && detail.enabled === 1 && detail.countdown > 0 &&
        detail.portal_count === 0 && detail.spawn_tasks === 0) {
      check(validCount(detail.wave_count), '等待波次的实体列表未读到');
    }
    result.waveCounters = detail.counters;
    result.waveStats = stats.filter(key => validCount(detail.counters[key])).length;
    check([0, 1].includes(detail.enabled) &&
      text(q('#director-enabled')) === (detail.enabled ? '已启用' : '未启用'), '波次开关不一致');
    check(text(q('#director-event-state')) === wave.state, '波次状态不一致');
    for (const key of stats) {
      const expected = shown(detail.counters[key]);
      const actual = text(field(key));
      check(actual === expected, key + ' 界面=' + actual + ' 查询=' + expected);
    }
    return world;
  }

  async function inspectResidents(invoke, world) {
    q('#navigation button[data-page="creatures"]').click();
    const rows = () => all('#dwarf-body tr[data-dwarf]');
    await wait(() => q('[data-creature-tab="矮人"].active') &&
      (rows().length || text(q('#dwarf-body'))?.includes('当前没有矮人')), '居民列表未就绪');
    const roster = await invoke('read_dwarves', {});
    check(roster?.ok && roster.pid === result.pid && roster.world_session === world &&
      roster.skipped === 0 && Array.isArray(roster.dwarves) && roster.count === roster.dwarves.length,
      roster?.error || '居民名单不完整或所属世界已变化');
    const people = roster.dwarves;
    result.dwarves = people.length;
    check(rows().length === people.length && people.every(d => d.address &&
      (d.kill_count == null || validCount(d.kill_count))) &&
      new Set(people.map(d => d.address)).size === people.length, '居民行数、身份或个人记录异常');
    result.personalCounts = people.filter(d => validCount(d.kill_count)).length;
    result.personalSample = people.slice(0, 6).map(d => d.kill_count ?? null);

    const row = i => q('#dwarf-body tr[data-dwarf="' + i + '"]');
    const panel = '#creature-inspector';
    const counter = '[data-worker-count]';
    const name = d => (d.name || '未命名').trim();
    const selected = (i, d) => row(i)?.getAttribute('aria-selected') === 'true' &&
      text(q(panel + ' .dwarf-title h2')) === name(d);
    const compare = (el, d) => {
      const value = text(el).replace(/^击败\s*/, '');
      check(value === shown(d.kill_count), '居民 ' + d.index + ' 击败数界面=' + value +
        ' 查询=' + shown(d.kill_count));
    };
    if (people.length) {
      check(visible(row(0)), '首位居民行不可见');
      row(0).click();
      await wait(() => selected(0, people[0]), '居民档案未就绪');
    }
    const inList = rows().some(el => visible(el.querySelector(counter)));
    const inPanel = visible(q(panel + ' ' + counter));
    result.personalVisible = inList || inPanel;
    check(!people.length || result.personalVisible, '居民档案缺少个人击败数');
    for (const [i, person] of people.entries()) {
      // data-dwarf is the position in this response, not the native roster slot.
      const tr = row(i);
      check(text(tr?.querySelector('.item-cell b')) === name(person), '居民名单顺序已变化 ' + i);
      if (inList) {
        const cell = tr.querySelector(counter);
        check(visible(cell), '列表缺少个人击败数 ' + i);
        compare(cell, person);
      }
      if (inPanel) {
        if (i) tr.click();
        await wait(() => selected(i, person) && visible(q(panel + ' ' + counter)), '居民档案未切换 ' + i);
        compare(q(panel + ' ' + counter), person);
      }
      if (inList || inPanel) result.personalChecked++;
    }
  }

  async function run() {
    await wait(() => window.__TAURI__?.core?.invoke && window.CTWLive &&
      visible(q('#navigation button[data-page="world"]')), '桌面界面未初始化');
    const invoke = window.__TAURI__.core.invoke;
    const connection = await invoke('connection_status', {});
    result.build = connection?.build ?? connection?.read_only_build;
    result.pid = connection?.pid;
    check(connection?.connected && result.build === build && Number.isInteger(result.pid) && result.pid > 0,
      '需要已加载世界的 Steam 27594712');
    const world = await inspectWaves(invoke);
    await inspectResidents(invoke, world);
    check(result.personalChecked===result.dwarves, '未逐个检查居民档案');
    const after = await invoke('connection_status', {});
    check(after?.connected && after.pid === result.pid && (after.build ?? after.read_only_build) === build,
      '检查期间游戏连接已变化');
    check(!window.__CTW_ERRORS?.length, '页面出现脚本错误');
    result.ok = true;
  }

  document.addEventListener('DOMContentLoaded', () => run()
    .catch(error => { result.error = String(error?.message || error).slice(0, 280); })
    .finally(() => { document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result); }), {once: true});
})();
