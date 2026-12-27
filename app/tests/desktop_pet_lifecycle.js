// Explicit desktop trial. The test process cannot remove any member of the
// original roster. Only a named addition in the same loaded world is eligible.
(() => {
  if (window !== window.top) return;
  const trial=/*PET_LIFECYCLE_TRIAL*/null;
  const kind='catowl_pet';
  const result={ok:false,stage:trial.action,events:[]};
  const q=s=>document.querySelector(s);
  const ensure=(v,msg)=>{if(!v)throw Error(msg);};
  const delay=ms=>new Promise(done=>setTimeout(done,ms));
  const note=()=>q('#pet-generation-note');
  async function wait(check,msg,limit=22000) {
    const end=performance.now()+limit;
    while(!check()){
      if(performance.now()>end)throw Error(msg+' '+(note()?.textContent||q('.pet-confirm-error')?.textContent||''));
      await delay(70);
    }
  }
  const read=async()=>{
    const data=await window.__TAURI__.core.invoke('get_pet_houses');
    ensure(data.ok && data.pid===trial.pid && data.world_session===trial.world && data.direct_only &&
      !data.pending_error && Array.isArray(data.pets),'本局或加载状态发生变化');
    ensure(data.pets.every(p=>Number.isSafeInteger(p.serial)&&p.serial>0) &&
      new Set(data.pets.map(p=>p.serial)).size===data.pets.length,'宠物编号不可确认');
    return data;
  };
  const byId=(data,id)=>data.pets.find(p=>p.serial===id);
  const others=(data,past)=>data.pets.filter(p=>!byId(past,p.serial));
  const assertKept=(before,after,except=[])=>{
    for(const p of before.pets){
      if(except.includes(p.serial))continue;
      const row=byId(after,p.serial);
      ensure(row && p.pet_type===row.pet_type && row.address===p.address,'原有宠物有变化 #'+p.serial);
    }
  };
  const card=pet=>q('[data-live-pet="'+pet.address+'"]');
  const requireCard=async pet=>{
    if(!card(pet)&&q('[data-pet-fold]')?.getAttribute('aria-expanded')==='false')q('[data-pet-fold]').click();
    await wait(()=>card(pet)?.querySelector('[data-pet-remove]'),'宠物卡片没有就绪');
    const item=card(pet);
    ensure(item.dataset.species===pet.pet_type&&item.innerText.includes('#'+pet.serial),'卡片编号不匹配');
    return item;
  };
  function field(sel,value){
    const input=q(sel);ensure(input&&!input.disabled,sel+' 不可用');
    input.value=String(value);
    input.dispatchEvent(new Event('input',{bubbles:true}));
    input.dispatchEvent(new Event('change',{bubbles:true}));
    ensure(input.value===String(value),'未读到输入值 '+sel);
  }
  async function finish(label) {
    await wait(()=>['error','confirmed'].includes(note()?.dataset.result),label+' 未完成');
    ensure(note().dataset.result==='confirmed',label+' '+note().textContent);
    result.events.push(note().textContent);
    await wait(()=>q('[data-v2="spawn-pets"]:enabled'),label+' 未释放按钮');
  }
  async function generate(before) {
    ensure(before.spawn_gate?.explored&&q('#pet-birth').textContent.includes('主传送门'),'主门未确认');
    field('#pet-kind',kind);field('#pet-count',2);
    q('[data-v2="spawn-pets"]').click();
    await finish('批量生成');
    const after=await read(),added=others(after,before);
    result.added=added.map(p=>[p.serial,p.map_col,p.map_row,p.hp]);
    ensure(added.length===2&&added.every(p=>p.pet_type===kind&&p.hp>0&&p.explored),'新增猫头鹰数量或类型与预期不符');
    assertKept(before,after);
    for(const pet of added)ensure((await requireCard(pet)).hasAttribute('data-recent'),'新宠物未标出');
    const target=added[0];
    ensure(!trial.protect.includes(target.serial),'禁止选中原宠物');
    (await requireCard(target)).querySelector('[data-pet-edit]').click();
    await wait(()=>q('#pet-health-target')&&q('[data-live-pet-health]:enabled'),'编辑窗');
    const hp=Number((target.hp_max*0.75).toFixed(2));
    field('#pet-health-target',hp);
    q('[data-live-pet-health]').click();
    await finish('编辑生命');
    const edited=byId(await read(),target.serial);
    result.edited=edited.hp;
    (await requireCard(edited)).querySelector('[data-v2^="pet-heal-"]').click();
    await finish('恢复生命');
    const restored=byId(await read(),target.serial);
    result.healed=restored.hp;
    ensure(Math.abs(edited.hp-hp)<0.06&&restored.hp===restored.hp_max,'单只生命验证失败');
  }
  async function removeOne(pet) {
    ensure(pet?.pet_type===kind&&trial.allowed.includes(pet.serial)&&!trial.protect.includes(pet.serial),'移除目标未经指定');
    const item=await requireCard(pet);
    item.querySelector('[data-pet-remove]').click();
    await wait(()=>q('[data-pet-remove-confirm]:enabled'),'移除确认框');
    ensure(q('.pet-confirm-note').innerText.includes('#'+pet.serial),'移除确认框目标不同');
    q('[data-pet-remove-confirm]').click();
    await finish('单只移除');
    const after=await read();
    ensure(!byId(after,pet.serial),'移除后目标仍在');
    return after;
  }
  async function refill(before){
    const target=byId(before,trial.allowed[0]);
    ensure(target&&trial.allowed.length===1,'补足试验只允许指定一个对象');
    const total=before.pets.filter(p=>p.pet_type===kind).length;
    field('#pet-kind',kind);
    field('#pet-refill-count',total);
    const btn=()=>q('[data-pet-refill-toggle]');
    ensure(btn()&&!btn().disabled&&btn().innerText.includes('启用'),'无法开启自动补足');
    btn().click();
    await finish('开启');
    let state=await read();
    ensure(state.auto_replenish?.enabled&&state.auto_replenish.generated===0&&state.auto_replenish.target_count===total,'初始目标不一致');
    try {
      await delay(1750);
      const still=await read();
      ensure(still.auto_replenish.generated===0&&still.pet_count===before.pet_count,'数量足够时产生额外宠物');
      const removed=await removeOne(target);
      assertKept(before,removed,[target.serial]);
      result.afterRemoval=removed.pet_count;
      const deadline=performance.now()+25000;
      while(performance.now()<deadline){
        await delay(350);
        state=await read();
        ensure(state.auto_replenish.enabled,state.auto_replenish.error||'补足意外停止');
        if(state.auto_replenish.generated>0)break;
      }
      ensure(state.auto_replenish.generated===1,'没有按缺口补一只');
      const added=others(state,before);
      result.added=added.map(p=>[p.serial,p.map_col,p.map_row,p.hp]);
      ensure(added.length===1&&added[0].pet_type===kind&&added[0].hp>0,'补足对象错误');
      assertKept(before,state,[target.serial]);
      await wait(()=>card(added[0])?.innerText.includes('#'+added[0].serial),'后台补足后界面未自动刷新',8000);
    } finally {
      if(btn()&&!btn().disabled&&btn().innerText.includes('停止')){
        btn().click();await finish('停止补足');
      }
    }
    await delay(1800);
    const after=await read();
    ensure(!after.auto_replenish.enabled && after.auto_replenish.generated===1&&after.pet_count===before.pet_count,'停止时数量不一致');
    assertKept(state,after);
  }
  // Inspect only. Resolve the staged file independently of the panel and
  // report the exact identities for comparison across application restarts.
  async function inspectSave(data){
    const args={topic:'pets',expected_pid:data.pid,expected_world_session:data.world_session};
    const disk=await window.__TAURI__.core.invoke('get_recent_play_record',args);
    const button=q('[data-play-record="pets"]');
    await wait(()=>button&&!button.hidden&&!button.textContent.includes('正在核对'),'宠物存档核对没有结束');
    if(!disk.ok){
      ensure(button.dataset.note==='pending'&&!q('[data-pet-save="saved"],[data-pet-save="live-only"]'),
        '未核实的存档被用来确认宠物');
      result.save={confirmed:false,error:disk.error};
      return;
    }
    ensure(disk.source==='current_save'&&disk.topic==='pets'&&disk.pid===data.pid&&
      disk.world_session===data.world_session&&Array.isArray(disk.data?.pets),'回执并非本世界的宠物记录');
    const stored=new Map(disk.data.pets);
    ensure(stored.size===disk.data.pets.length,'存档中有重复编号');
    const present=data.pets.map(p=>[p.serial,p.pet_type]);
    const saved=present.filter(([n,k])=>stored.get(n)===k);
    const liveOnly=present.filter(([n,k])=>stored.get(n)!==k);
    const diskOnly=disk.data.pets.filter(([n,k])=>byId(data,n)?.pet_type!==k);
    const cached=await window.__TAURI__.core.invoke('get_recent_play_record',{...args,known:disk.tag});
    ensure(cached.ok&&cached.unchanged===true&&cached.data===null&&cached.key===disk.key&&
      cached.tag===disk.tag&&cached.pid===data.pid&&cached.world_session===data.world_session,
      '同一世界的存档缓存未通过复核');
    button.click();
    await wait(()=>q('[data-pet-save-detail]')?.textContent.includes(disk.file),'详情与本世界文件不符');
    const rows=[...document.querySelectorAll('.play-record-detail .row-between')];
    ensure(rows.length===present.length+diskOnly.length,'存档对照遗漏了宠物');
    for(const [items,state] of [[saved,'已保存'],[liveOnly,'仅本局'],[diskOnly,'仅存档']]){
      for(const [n] of items)ensure(rows.some(row=>row.querySelector('span')?.textContent.endsWith('#'+n)&&
        row.querySelector('small')?.textContent===state),'对照状态不符 #'+n);
    }
    q('.dialog-head [data-action="close-dialog"]').click();
    result.save={confirmed:true,slot:disk.slot,file:disk.file,saved,liveOnly,diskOnly};
  }
  async function run(){
    await wait(()=>window.navigate&&window.CTWLive,'初始化');
    window.navigate('creatures','pets');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-v2="spawn-pets"]:enabled')&&q('[data-pet-refill-toggle]:enabled'),'宠物页');
    const before=await read();
    ensure(!before.auto_replenish.enabled,'重开后存在未预期的补足任务');
    ensure(trial.protect.every(n=>byId(before,n)),'原名单有变化');
    ensure(before.pets.length===trial.initial.length&&trial.initial.every(n=>byId(before,n)),'试验期间名单变化');
    if(trial.action==='pair'){
      ensure(trial.initial.length===trial.protect.length&&!trial.allowed.length,'本次只允许一次批量生成');
      await generate(before);
    } else if (trial.action==='refill'){
      await refill(before);
    } else if (trial.action==='remove'){
      for(const serial of trial.allowed){
        const current=await read();
        const next=await removeOne(byId(current,serial));
        assertKept(current,next,[serial]);
      }
      await delay(1900);
      const after=await read();
      ensure(!after.auto_replenish.enabled && after.pet_count===before.pet_count-trial.allowed.length,'已停止仍补充了宠物');
      assertKept(before,after,trial.allowed);
    } else if (trial.action==='inspect'){
      await inspectSave(before);
    } else throw Error('未指定试验');
    result.count=(await read()).pet_count;
    ensure(!window.__CTW_ERRORS?.length,'脚本异常 '+window.__CTW_ERRORS?.join(' '));
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e.message||e);
    result.note=note()?.textContent;
    result.dialog=q('.pet-confirm-error')?.textContent;
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
