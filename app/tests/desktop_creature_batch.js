(() => {
  'use strict';
  if(window!==window.top)return;
  const result={ok:false,checked:[],submitted:false};
  const q=s=>document.querySelector(s);
  const check=(cond,reason)=>{if(!cond)throw Error(reason);};
  const ready=async(fn,msg)=>{
    const end=performance.now()+17000;
    while(!fn()){
      if(performance.now()>end)throw Error(msg);
      await new Promise(r=>setTimeout(r,60));
    }
  };
  const change=(node,name,value)=>{
    node[name]=value;node.dispatchEvent(new Event(name==='value'&&node.tagName==='INPUT'?'input':'change',{bubbles:true}));
  };
  async function run(){
    await ready(()=>window.CTWLive&&window.navigate&&window.designState,'桌面未启动');
    window.navigate('creatures','');
    await ready(()=>q('#ground-animal-picker:not([disabled]):not([hidden])'),'没有自由生成入口');
    const button=q('#ground-animal-picker');
    const dwarf=q('[data-action="spawn-dwarf"]');
    check(button.nextElementSibling===dwarf&&Math.abs(button.getBoundingClientRect().top-dwarf.getBoundingClientRect().top)<3,'生物管理标题栏布局错误');
    button.click();
    await ready(()=>q('#cm-total')&&q('.cm-option'),'目录未加载');
    const owner=await window.__TAURI__.core.invoke('get_creature_list');
    const map=await window.__TAURI__.core.invoke('get_ground_animal_map',{pid:owner.pid,world_session:owner.world_session});
    check(map.ok&&map.catalog.length===320,'未读取完整目录');
    result.total=q('#cm-total').textContent;
    const species=map.catalog;
    const list=()=>[...document.querySelectorAll('.cm-option')];
    const select=id=>{
      change(q('#animal-search'),'value',id);
      const entry=list().find(b=>b.dataset.species===id);
      check(entry,'没有找到 '+id);
      entry.click();
    };
    change(q('#animal-ready'),'checked',false);
    select('kraken');
    check(q('.cm-reason')&&!q('#animal-submit'),'海妖不应使用普通地面流程');
    change(q('#animal-search'),'value','');
    change(q('#animal-ready'),'checked',true);
    change(q('#animal-group'),'value','monster');
    check(list().every(b=>b.dataset.kind==='monster'),'怪物分类筛选错误');
    select('zombie');
    const shared=q('[data-placement-map]');
    check(shared && shared.clientWidth>250,'没有共用的选点地图');
    const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
    q('.cm-jump').click();await frame();
    const view=shared.dataset.center,zoom=shared.dataset.zoom;
    check(Number(zoom)>1,'未定位主门');
    select('skeleton_builder');
    await frame();
    check(q('[data-placement-map]')===shared&&shared.dataset.zoom===zoom&&shared.dataset.center===view,'切换长名称物种后地图重置');
    result.view=[view,zoom];
    select('zombie');
    q('[data-animal-mode="many"]').click();
    const coords=[];
    for(let i=0;i<map.terrain.length&&coords.length<3;i++){
      if(map.terrain[i]==='+')coords.push([i%map.width,Math.floor(i/map.width)]);
    }
    check(coords.length===3,'没有足够的可用地形');
    for (const [x,y] of coords){
      change(q('#entity-col'),'value',String(x));change(q('#entity-row'),'value',String(y));
      q('[data-batch-add]').click();
    }
    check(q('[data-batch-count]').textContent.includes('3 / 16'),'自由三点未记录');
    check(!q('#animal-plan').disabled,'核对按钮未启用');
    check(q('[data-placement-map]')===shared&&shared.width>100&&shared.height>100,'批量下共用的地图不可用');
    result.points=coords;
    q('#animal-plan').click();
    await ready(()=>q('#animal-submit')||q('[data-status="error"]'),'预检未结束');
    check(q('#animal-submit')?.textContent.includes('3 只僵尸'),'没有得到三点确认摘要');
    result.summary=q('#animal-receipt').textContent.slice(0,128);
    // Intentionally never click the submit button.
    result.checked.push('free');
    q('[data-batch-undo]').click();
    check(!q('#animal-submit'),'撤销后保留了失效确认');
    q('[data-batch-mode="same"]').click();
    change(q('#entity-count'),'value','6');
    select('skeleton_builder');
    await frame();
    check(shared.dataset.zoom===zoom&&shared.dataset.center===view,'切换模式后地图重置');
    check(q('#entity-count').value==='6'&&!q('#animal-plan').disabled,'同点数量未保留');
    const x=q('#entity-col').value,y=q('#entity-row').value;
    q('#animal-plan').click();
    await ready(()=>q('#animal-submit')||q('[data-status="error"]'),'同点预检未结束');
    const label=q('#animal-receipt').textContent;
    check(q('#animal-submit')?.textContent.includes('6 只')&&label.includes('('+x+', '+y+') × 6'),'未核实长名称同点摘要');
    result.same=label.slice(0,125);
    result.checked.push('same');
    for (const mode of ['horizontal','vertical','grid','diagonal']) {
      q('[data-batch-mode="'+mode+'"]').click();
      check(q('#entity-count')&&q('[data-batch-direction]')&&!q('#animal-submit'),'排列切换异常');
      result.checked.push(mode);
    }
    q('[data-batch-convert]').click();
    check(q('[data-batch-mode="free"]').getAttribute('aria-pressed')==='true','转为自由点失败');
    check(!window.__CTW_ERRORS?.length,'界面脚本出错');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e);result.detail=q('#animal-receipt')?.textContent?.slice(0,140);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
