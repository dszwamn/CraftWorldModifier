// A preset stores item IDs only. Roster, slot indices and preview tokens are per visit.
window.CTWOutfits=({invoke,escape:esc,toast,getSession,roster,avatar,sameDwarfRead,itemPicture,onApplied,reportIpc,clearIpcNotice})=>{
  const key='ctw.equipment.outfits.v1';
  const validSlot=/^(?:item_[12]|helmet|pick|armor|weapon|boots|axe)$/;
  const validName=name=>typeof name==='string'&&name.trim().length>0&&name.length<=40&&!/[\u0000-\u001f\u007f]/.test(name);
  const validSlots=obj=>obj&&typeof obj==='object'&&!Array.isArray(obj)&&
    Object.keys(obj).length>0&&Object.entries(obj).every(([k,id])=>validSlot.test(k)&&(id===null||
      typeof id==='string'&&!!id.trim()&&id.length<=512&&!/[\u0000-\u001f\u007f]/.test(id)));
  let store=new Map(),storageError='';
  function read(){
    try{
      const rows=JSON.parse(localStorage.getItem(key)||'[]');
      if(!Array.isArray(rows)||!rows.every(r=>r&&validName(r.name)&&validSlots(r.slots)))throw Error();
      const next=new Map(rows.map(r=>[r.name,r.slots]));
      if(next.size!==rows.length)throw Error();
      store=next;storageError='';
    }catch{storageError='本机方案读取失败，已保留原始数据。';}
  }
  function persist(next){
    if(storageError){toast(storageError);return false;}
    try{localStorage.setItem(key,JSON.stringify([...next].map(([name,slots])=>({name,slots}))));}
    catch{toast('保存失败，请检查本机存储空间。');return false;}
    store=next;return true;
  }
  read();
  const state={targets:new Set(),version:0,epoch:-1,catalog:null,equipment:{},busy:false};
  let host=null,selected='',askDelete='',edited=false;
  const q=sel=>host?.querySelector(sel);
  const html=(el,content)=>{if(el&&el.outfitMarkup!==content){el.innerHTML=content;el.outfitMarkup=content;}};
  const slots=()=>state.catalog?.equipment_slots||[];
  const field=(k,id)=>slots().find(s=>s.key===k)?.options.filter(o=>o.id===id)||[];
  const draft=()=>Object.entries(state.equipment);
  const available=()=>draft().every(([k,id])=>slots().some(s=>s.key===k)&&(id===null||field(k,id).length===1));
  const current=()=>roster().filter(row=>row.address&&Number.isInteger(row.index));
  const selectedRows=()=>current().filter(row=>state.targets.has(row.address));
  function request(){
    const s=getSession(),rows=selectedRows();
    if(!s.connected||s.epoch!==state.epoch||!rows.length||rows.length!==state.targets.size||
        !draft().length||!available()||s.failed||state.error)return null;
    return {indices:rows.map(row=>row.index),equipment:{...state.equipment}};
  }
  function invalidate(message=''){
    state.version++;state.preview=null;state.message=message;askDelete='';
  }
  function changeSelected(name){
    selected=name;edited=false;
    state.equipment={...(store.get(name)||{})};
    q('#outfit-name').value=name;
    invalidate();paint();
  }
  function save(){
    const name=q('#outfit-name').value.trim();
    if(!validName(name)){q('#outfit-name').focus();return toast('请输入 1 至 40 个字的方案名称');}
    if(!validSlots(state.equipment)||!available())return toast('请先选好装备');
    if(name!==selected&&store.has(name))return toast('方案已存在，请另取名称或先载入原方案');
    const next=new Map(store);next.set(name,{...state.equipment});
    if(!persist(next))return;
    changeSelected(name);toast('已保存装备方案「'+name+'」');
  }
  function drawPicker(){
    const picker=q('.equip-picker');
    const error=state.error||state.catalog?.equipment_error;
    if(error||!slots().length){
      const txt=error||(!getSession().connected?'请先连接游戏':'正在读取装备…');
      html(picker,`<div class="help">${esc(txt)}${error?' <button type="button" class="textbtn" data-retry-training>重试</button>':''}</div>`);
      picker.catalog=null;return;
    }
    if(picker.catalog!==state.catalog){
      picker.catalog=state.catalog;
      html(picker,slots().map(slot=>`<label class="field"><span>${esc(slot.title)}</span>
        <select data-live-training-equip="${esc(slot.key)}"><option value="">保持原装备</option>
        <option value="-1">卸下装备</option>${slot.options.map(o=>`<option value="${o.value}">${esc(o.name||o.id)}</option>`).join('')}</select></label>`).join(''));
    }
    for(const el of picker.querySelectorAll('select')){
      const k=el.dataset.liveTrainingEquip,id=state.equipment[k];
      const matches=id?field(k,id):[];
      const missing=id!=null&&matches.length!==1;
      let issue=el.querySelector('[data-outfit-unavailable]');
      if(missing){
        if(!issue){issue=new Option('','missing');issue.dataset.outfitUnavailable='';issue.disabled=true;el.add(issue);}
        issue.textContent='请重选 · '+id;
      }else issue?.remove();
      const value=missing?'missing':id===undefined?'':id===null?'-1':String(matches[0].value);
      if(el.value!==value)el.value=value;
      el.classList.toggle('outfit-missing',missing);
      el.disabled=state.busy;
    }
  }
  function drawPresets(){
    const list=q('#outfit-select'),input=q('#outfit-name');
    html(list,'<option value="">新方案</option>'+[...store.keys()].map(n=>`<option value="${esc(n)}">${esc(n)}</option>`).join(''));
    list.value=selected;
    list.disabled=input.disabled=state.busy;
    q('[data-outfit-remove]').disabled=state.busy||!selected;
    q('[data-outfit-remove]').textContent=askDelete?'确认删除':'删除';
    q('[data-outfit-new]').disabled=state.busy;
    const button=q('[data-outfit-save]');
    button.textContent=selected&&input.value.trim()===selected?'更新方案':'保存方案';
    button.disabled=!!storageError||state.busy||!available()||!draft().length;
    q('#outfit-note').textContent=storageError||(draft().length&&!available()&&state.catalog?
      '有装备在本局缺失或编号重复，请重选或改为保持原装备。':
      edited?'尚未保存。使用新名称可另存一份。':'方案保存在本机，只保存装备，不保存所选矮人。');
  }
  function describe(k,v){
    if(v===-1)return '未装备';
    const item=slots().find(s=>s.key===k)?.options.find(o=>o.value===v);
    return item?.name||item?.id||'装备 #'+v;
  }
  function showPlan(){
    const s=getSession(),req=request(),preview=state.preview,entries=draft();
    const warning=s.warning||preview?.roster_warning;
    const shown=preview?.rows||[], skipped=preview?.skipped||[];
    const details=shown.map(r=>`<h3>${esc(current().find(d=>d.index===r.idx)?.name||r.name)}</h3>`+
      r.equipment_changes.map(c=>`<div class="diff-line"><span>${esc(c.name||c.key)}</span><span>${esc(describe(c.key,c.before))} → ${esc(describe(c.key,c.after))}</span></div>`).join('')).join('')+
      skipped.map(r=>`<div class="diff-line"><span>${esc(r.name||'矮人 #'+r.idx)}</span><span>${esc(r.reason)}</span></div>`).join('');
    const pending=entries.map(([k,id])=>{
      const slot=slots().find(s=>s.key===k),item=id&&field(k,id)[0];
      return `<div class="outfit-item">${item?itemPicture(item.id,item.name||item.id):''}<span>${esc(slot?.title||k)}</span><b>${esc(id===null?'卸下装备':item?.name||id)}</b></div>`;
    }).join('');
    const reason=state.busy?(state.writing?'正在更换装备…':'正在核对当前装备…'):state.message||
      (!entries.length?'选择装备或载入已保存的方案。':!state.targets.size?'请在左侧勾选要换装的矮人。':
        !available()?'先处理不可用的装备。':'其余槽位不变。应用时将自动核对名单和装备。');
    const blocked=!req||s.readOnly||warning||state.busy||s.skipped||
      (preview&&(!shown.length||skipped.some(r=>r.reason!=='装备已符合方案')));
    const caption=state.targets.size?'应用到所选 '+state.targets.size+' 人':'应用到所选矮人';
    html(q('.preview-pane'),`<div class="panel-head"><h2>${preview?'装备变化':'本次换装'}</h2><span class="tag">${entries.length} 个槽位</span></div>
      <div class="diff-table">${details||pending||'<div class="empty-state">未指定装备</div>'}</div>
      <div class="outfit-feedback${preview?' preview-summary':''}" role="status">${esc(warning||(preview?'将更换 '+shown.length+' 人 · 跳过 '+skipped.length+' 人':reason))}</div>
      ${s.readOnly?'<p class="help">当前版本只可预览。</p>':''}
      <button type="button" class="btn primary full" data-v2="apply-training" ${blocked?'disabled':''}>${caption}</button>`);
    q('[data-v2="preview-training"]').disabled=!req||state.busy;
  }

  function paint(){
    const layout=document.querySelector('.training-layout');
    const s=getSession();
    if(!layout||!s.active){if(host){host=null;state.targets.clear();invalidate();}return;}
    if(state.epoch!==s.epoch){
      Object.assign(state,{epoch:s.epoch,catalog:null,loading:false,error:'',busy:false,writing:false,targets:new Set(),equipment:{}});
      selected='';edited=false;host=null;invalidate();
    }
    if(host!==layout){
      host=layout;read();invalidate();state.targets.clear();
      if(selected&&!store.has(selected)){selected='';state.equipment={};edited=false;}
      q('#outfit-name').value=selected;
      bind(layout);
    }
    const rows=current(),present=new Set(rows.map(row=>row.address));
    for(const id of state.targets)if(!present.has(id)){state.targets.delete(id);invalidate('所选居民已离开，请重新核对。');}
    const empty=s.error||(!s.connected?'请先连接游戏':s.loaded?'本局暂无矮人':'正在读取矮人名单…');
    const disabled=state.busy?'disabled':'';
    const rosterRows=rows.map((r,i)=>`<div class="target-row"><label>
      <input type="checkbox" data-live-training-target="${esc(r.address)}" ${disabled} ${state.targets.has(r.address)?'checked':''}>
      ${avatar(i)}<span>${esc(r.name||'未命名')}<br><small>${esc(r.gender||'')} · #${r.index+1}</small></span></label></div>`).join('');
    html(q('.training-targets'),`<div class="panel-head"><h2>选择矮人</h2><small>已选 ${state.targets.size} / ${s.loaded?rows.length:'—'}</small></div>
      <div class="row-between"><button type="button" class="textbtn" data-v2="training-select-all" ${disabled}>${rows.length>40?'选择前 40 人':'全选'}</button>
      <button type="button" class="textbtn" data-v2="training-select-none" ${disabled}>清空</button></div>
      <div class="training-roster">${rosterRows||'<div class="empty-state">'+esc(empty)+'</div>'}</div>
      ${s.skipped?'<p class="help">有居民未能确认，请刷新名单。</p>':''}`);
    drawPicker();drawPresets();showPlan();
    if(s.connected&&!state.catalog&&!state.loading&&!state.error){
      const ticket=state.epoch;
      state.loading=true;
      invoke('get_dwarf_training_profiles').then(r=>{
        if(ticket!==getSession().epoch)return;
        if(!r?.ok||r.equipment_error||r.pid!=null&&r.pid!==s.pid)throw Error(r?.error||r?.equipment_error||'装备来源已变化，请刷新');
        const rows=r.equipment_slots;
        if(!Array.isArray(rows)||!rows.length||new Set(rows.map(slot=>slot.key)).size!==rows.length||
          !rows.every(slot=>validSlot.test(slot.key)&&Array.isArray(slot.options)&&slot.options.every(o=>
            typeof o.id==='string'&&o.id&&Number.isInteger(o.value)&&o.value>=0)))throw Error('装备目录不完整');
        state.catalog=r;
      }).catch(e=>{if(ticket===getSession().epoch)state.error=String(e?.message||e);})
      .finally(()=>{if(ticket===getSession().epoch){state.loading=false;paint();}});
    }
  }
  function verify(result,args){
    if(!result?.ok)throw Error(result?.error||'无法读取装备差异');
    const s=getSession(),rows=result.rows,skipped=result.skipped,ids=new Set(args.indices);
    if(result.pid!==s.pid)throw Error('游戏进程已变化，请刷新后核对');
    if(result.profile?.id!=='equipment_only'||!Array.isArray(rows)||!Array.isArray(skipped)||
       result.changed!==rows.length||!/^[a-f0-9]{64}$/i.test(result.revision||''))throw Error('装备预览不完整，请刷新');
    for(const r of [...rows,...skipped]){
      const worker=current().find(d=>d.index===r.idx);
      if(!ids.delete(r.idx)||!worker||!r.address||!sameDwarfRead(r,worker)||
         r.name&&worker.native_name&&r.name!==worker.native_name)throw Error('预览对象与当前名单不一致，请刷新');
    }
    if(ids.size)throw Error('缺少所选居民的预览');
    for(const r of rows){
      const changes=r.equipment_changes;
      if(!Array.isArray(r.skill_changes)||r.skill_changes.length||!Array.isArray(changes)||!changes.length||
         new Set(changes.map(c=>c.key)).size!==changes.length||changes.some(c=>{
           if(!Object.hasOwn(args.equipment,c.key)||!Number.isInteger(c.before)||!Number.isInteger(c.after))return true;
           const id=args.equipment[c.key];
           return (id===null?-1:field(c.key,id)[0]?.value)!==c.after;
         }))throw Error('装备目录或目标已变化，预览字段与目标不一致，请刷新后重新选择');
    }
    return result;
  }
  async function run(apply){
    const args=request(),s=getSession(),view=host;
    if(!args||state.busy||apply&&(s.readOnly||s.skipped||s.warning))return;
    const stamp=++state.version,signature=JSON.stringify(args);
    const same=()=>stamp===state.version&&host===view&&view.isConnected&&s.epoch===getSession().epoch&&
      signature===JSON.stringify(request());
    let action='preview_equipment_loadout';
    state.busy=true;state.message='';paint();
    try{
      let plan=apply?state.preview:null;
      if(!plan){
        const result=await invoke(action,args);
        if(!same())return;
        plan=verify(result,args);
        clearIpcNotice(action);
      }
      state.preview=plan;
      if(!apply||!plan.rows.length||plan.roster_warning||plan.skipped.some(r=>r.reason!=='装备已符合方案'))return;
      const now=getSession();
      if(!same()||now.skipped||now.warning||now.readOnly||now.pid!==s.pid)return;
      state.writing=true;state.preview=null;paint();
      action='apply_equipment_loadout';
      const result=await invoke(action,{...args,expected_revision:plan.revision});
      if(s.epoch!==getSession().epoch)return;
      onApplied();
      if(!result?.ok||result.pid!==s.pid||result.readback_ok!==true||result.changed!==plan.changed||result.revision!==plan.revision||
         result.profile?.id!=='equipment_only')throw Error(result?.error||'无法确认装备变化，请核对当前装备');
      clearIpcNotice(action);
      const msg='已为 '+result.changed+' 位矮人换装'+(plan.skipped.length?'，另有 '+plan.skipped.length+' 位装备已符合方案':'');
      if(view===host){state.targets.clear();invalidate(msg);}
      toast(msg);
    }catch(e){
      if(s.epoch!==getSession().epoch)return;
      if(host===view&&stamp===state.version){
        state.preview=null;state.message=String(e?.message||e);reportIpc(action,e);
      }else if(state.writing)toast(String(e?.message||e));
    }finally{
      if(s.epoch===getSession().epoch){state.busy=false;state.writing=false;paint();}
    }
  }
  function refresh(){
    if(state.busy||state.loading)return;
    state.catalog=null;state.error='';invalidate();paint();
  }
  function bind(root){
    root.addEventListener('input',e=>{if(e.target.id==='outfit-name'){askDelete='';drawPresets();}});
    root.addEventListener('change',e=>{
      if(state.busy||root!==host)return;
      const el=e.target;
      if(el.id==='outfit-select')return changeSelected(el.value);
      const {liveTrainingEquip:k,liveTrainingTarget:address}=el.dataset;
      if(k!=null){
        const item=slots().find(s=>s.key===k)?.options.find(o=>String(o.value)===el.value);
        if(!el.value)delete state.equipment[k];
        else if(el.value==='-1')state.equipment[k]=null;
        else if(item)state.equipment[k]=item.id;
        else return;
        edited=true;
      }else if(address!=null){
        if(!el.checked)state.targets.delete(address);
        else if(state.targets.size<40)state.targets.add(address);
        else {el.checked=false;toast('每次最多选择 40 名矮人');return;}
      }else return;
      invalidate();paint();
    });
  }
  // V2 command routing runs on document capture, before a panel listener.
  window.addEventListener('click',e=>{
      const b=e.target.closest('button');
      if(!host?.isConnected||!b||!host.contains(b))return;
      e.preventDefault();e.stopImmediatePropagation();
      if(b.disabled||state.busy)return;
      if(b.hasAttribute('data-outfit-new'))return changeSelected('');
      if(b.hasAttribute('data-outfit-save'))return save();
      if(b.hasAttribute('data-retry-training'))return refresh();
      if(b.hasAttribute('data-outfit-remove')&&selected){
        if(askDelete!==selected){askDelete=selected;return drawPresets();}
        const copy=new Map(store);copy.delete(selected);
        if(persist(copy)){changeSelected('');toast('已删除本机方案，矮人装备不变');}
        return;
      }
      const action=b.dataset.v2;
      if(action==='training-select-all'||action==='training-select-none'){
        state.targets=new Set(action==='training-select-all'?current().slice(0,40).map(r=>r.address):[]);
        invalidate();paint();return;
      }
      if(action==='preview-training'||action==='apply-training')run(action==='apply-training');
  },true);
  return {state,paint,refresh};
};
