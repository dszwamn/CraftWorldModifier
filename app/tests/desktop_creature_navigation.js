(() => {
  if (window !== window.top) return;
  const result = { ok: false, checks: 0 };
  const check = (value, message) => {
    if (!value) throw Error(message);
    result.checks += 1;
  };
  const wait = async (predicate, message) => {
    const deadline = performance.now() + 12000;
    while (!predicate()) {
      if (performance.now() > deadline) throw Error(message);
      await new Promise(resolve => setTimeout(resolve, 50));
    }
  };
  async function run() {
    await wait(() => window.navigate && window.designState && window.render, '界面未初始化');
    window.navigate('creatures', 'pets');
    await wait(() => window.designState.v2View === 'pets', '宠物管理页未打开');
    await window.CTWLive.refresh();
    await wait(() => document.querySelector('[data-pet-panel]') &&
      document.querySelector('#live-pet-total')?.textContent.trim(), '宠物管理页未完成数据刷新');
    check(document.querySelector('[data-pet-panel]'), '宠物管理页缺少主面板');
    check(document.querySelector('[data-go="creatures"][data-view=""]'), '缺少居民列表返回入口');
    document.querySelector('[data-go="creatures"][data-view=""]').click();
    await wait(() => window.designState.v2View === '', '居民列表无法返回');
    check(window.designState.page === 'creatures', '返回后页面错误');
    window.navigate('creatures', 'pets');
    await wait(() => window.designState.v2View === 'pets', '第二次宠物管理页未打开');
    document.querySelector('#navigation [data-page="creatures"]').click();
    await wait(() => window.designState.v2View === '', '侧栏无法返回居民列表');
    await window.CTWLive.refresh();
    const spawn = document.querySelector('[data-action="spawn-dwarf"]');
    check(spawn && !spawn.disabled, '矮人生成入口未启用');
    spawn.click();
    await wait(() => document.querySelector('#dwarf-spawn-gender') &&
      document.querySelector('[data-live-dwarf-spawn-confirm]'), '矮人生成对话框未打开');
    const gender=document.querySelector('#dwarf-spawn-gender');
    const name=document.querySelector('#dwarf-spawn-name');
    check(name.disabled, '随机生成时姓名应由游戏分配');
    const skills=Array.from(document.querySelectorAll('[data-dwarf-spawn-skill] [data-skill-slot]'));
    if(document.querySelector('[data-dwarf-spawn-skill]')){
      check(skills.length===3&&skills.every(s=>!s.value&&s.options.length===15), '生成的三格技能应默认随机');
    }
    for (const value of ['male','female','random']) {
      gender.value=value;
      gender.dispatchEvent(new Event('change',{bubbles:true}));
      check(name.value==='-1', '切换性别后残留旧姓名');
      if (value!=='random') {
        check(!name.disabled && name.options.length>1,'姓名列表未就绪');
        result[value]=name.options.length-1;
        name.selectedIndex=1;
      } else check(name.disabled,'随机生成仍能指定旧姓名');
    }
    document.getElementById('overlay-root').innerHTML = '';
    result.ok = true;
  }
  document.addEventListener('DOMContentLoaded', () => run()
    .catch(error => { result.error = String(error?.message || error); })
    .finally(() => { document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result); }), { once: true });
})();
