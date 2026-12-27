(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  async function run() {
    await window.CTWLive.refresh();
    const catalog = await window.__TAURI__.core.invoke('get_procurement_catalog', {include_all:true});
    if (!catalog?.ok || !Array.isArray(catalog.rows) || !catalog.rows.length)
      throw Error(catalog?.error || '商店目录未读取');
    const find = id => catalog.rows.find(row => row.id?.toLowerCase() === id);
    const dirt = find('dirt');
    const rice = find('a_cup_of_rice');
    if (!dirt || dirt.category !== '资源/材料' || dirt._order !== 0)
      throw Error('dirt 未使用游戏资源分类或 order');
    if (!rice || rice.category !== '食物/饮品' || rice._order !== 3320)
      throw Error('米饭未使用游戏资源分类或 order');
    result.count = catalog.rows.length;
    result.first = catalog.rows.slice(0, 12).map(row => ({id:row.id, category:row.category, order:row._order}));
    result.categories = Array.from(new Set(catalog.rows.map(row => row.category)));
    result.ok = true;
  }
  window.addEventListener('DOMContentLoaded', () => {
    run().catch(error => {result.error = String(error);})
      .finally(() => {document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);});
  }, {once:true});
})();
