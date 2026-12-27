(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  async function run() {
    await window.CTWLive.refresh();
    const roster = await window.__TAURI__.core.invoke('read_dwarves');
    if (!roster?.ok || !Array.isArray(roster.dwarves) || !roster.dwarves.length)
      throw Error(roster?.error || '矮人列表未读取');
    const dwarf = roster.dwarves[0];
    const before = await window.__TAURI__.core.invoke('get_dwarf_backpack', {idx:dwarf.index});
    if (!before?.ok || !Number.isInteger(before.capacity)) throw Error(before?.error || '背包容量未读取');
    const target = before.capacity < 256 ? before.capacity + 1 : before.capacity;
    const changed = target !== before.capacity;
    const applied = await window.__TAURI__.core.invoke('set_dwarf_backpack_capacity', {
      idx:dwarf.index, target
    });
    if (!applied?.ok || applied.readback_ok !== true || applied.after !== target)
      throw Error(applied?.error || '背包容量写入读回失败');
    const changedRead = await window.__TAURI__.core.invoke('get_dwarf_backpack', {idx:dwarf.index});
    if (!changedRead?.ok || changedRead.capacity !== target) throw Error('背包容量应用后读回不一致');
    const restored = await window.__TAURI__.core.invoke('set_dwarf_backpack_capacity', {
      idx:dwarf.index, target:before.capacity
    });
    if (!restored?.ok || restored.readback_ok !== true || restored.after !== before.capacity)
      throw Error(restored?.error || '背包容量恢复失败');
    const after = await window.__TAURI__.core.invoke('get_dwarf_backpack', {idx:dwarf.index});
    if (!after?.ok || after.capacity !== before.capacity) throw Error('背包容量恢复读回不一致');
    result.index = dwarf.index;
    result.before = before.capacity;
    result.target = target;
    result.changed = changed;
    result.after = after.capacity;
    result.ok = true;
    await sleep(20);
  }
  window.addEventListener('DOMContentLoaded', () => {
    run().catch(error => {result.error = String(error);})
      .finally(() => {document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);});
  }, {once:true});
})();
