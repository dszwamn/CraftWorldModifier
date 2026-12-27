(() => {
  if (window !== window.top) return;
  const req=__GROUND_OPTIONS__;
  const report={ok:false,submitted:false};
  const $=s=>document.querySelector(s);
  const check=(ok,msg)=>{if(!ok) throw Error(msg);};
  const wait=async(fn,msg)=>{
    const deadline=performance.now()+28000;
    while(!fn()){
      if(performance.now()>deadline) throw Error(msg);
      await new Promise(r=>setTimeout(r,50));
    }
  };
  async function roster(){
    const r=await window.__TAURI__.core.invoke('get_creature_list');
    check(r.ok && r.pid===req.pid && r.world_session===req.world && Array.isArray(r.creatures),'world changed');
    return r.creatures.filter(c=>c.id===req.species && c.hp>0);
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate&&window.designState,'初始化超时');
    window.navigate('creatures','');
    await wait(()=>$('#ground-animal-picker:not([disabled]):not([hidden])'),'未显示自由生成入口');
    const trigger=$('#ground-animal-picker');
    check(trigger.getBoundingClientRect().width>0,'按钮不可见');
    check(trigger.nextElementSibling?.dataset.action==='spawn-dwarf'&&!trigger.closest('.creature-toolbar'),'自由生成没有紧挨生成矮人');
    trigger.click();
    await wait(()=>$('#animal-species') && $('#pet-point-use') && $('#pet-map-canvas') ||
      ($('#cm-loading') && !/加载中|读取当前世界/.test($('#cm-loading').textContent)),'地形超时');
    check($('#animal-species'),'无法载入候选动物');
    const available=()=>[...document.querySelectorAll('#animal-species [data-species]')].map(n=>n.dataset.species);
    report.species=available().slice(0,10);
    check(available().includes(req.species),'物种未在当前世界核实');
    $('#animal-species [data-species="'+req.species+'"]').click();
    check($('#cm-id').textContent.startsWith(req.species+' '),'预选物种未生效');
    const fill=(x,y)=>{
      for(const [id,value] of [['x',x],['y',y]]){
        const el=$('#pet-point-'+id);el.value=String(value);el.dispatchEvent(new Event('input',{bubbles:true}));
      }
    };
    const use=$('#pet-point-use');
    check(use.disabled,'空白不能回落到主门');
    fill(-1,req.row);
    check(use.disabled,'不允许越界');
    fill(req.col,req.row);
    check(!use.disabled,'落点不可用');
    const before=await roster();
    report.before=before.length;
    report.target=[req.col,req.row];
    use.click();
    await wait(()=>$('#animal-submit') || $('#animal-receipt')?.dataset.status==='error','核对超时');
    check($('#animal-submit'),'核对未通过');
    report.summary=$('#animal-receipt').textContent.slice(0,120);
    check(report.summary.includes(req.col+', '+req.row) && report.summary.includes('绵羊'),'确认摘要有误');
    fill(req.col+1,req.row);
    check(!$('#animal-submit'),'选点变化后仍可提交');
    fill(req.col,req.row);
    use.click();
    await wait(()=>$('#animal-submit')||$('#animal-receipt')?.dataset.status==='error','二次预检超时');
    check($('#animal-submit'),'二次预检未通过');
    const other=available().find(id=>id!==req.species);
    check(!!other,'没有可核实的对照物种');
    $('#animal-species [data-species="'+other+'"]').click();
    check(!$('#animal-submit'),'物种变化后仍可提交');
    const after=await roster();
    report.after=after.length;
    check(!after.some(v=>!before.some(b=>b.serial===v.serial)),'预检期间有其他同类出现，无法证实');
    report.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    report.error=String(e?.message||e).slice(0,135);
    report.detail=[$('#cm-placement')?.textContent?.slice(0,64),$('#pet-point-feedback')?.textContent,$('#animal-receipt')?.textContent?.slice(0,98)];
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(report);}),{once:true});
})();
