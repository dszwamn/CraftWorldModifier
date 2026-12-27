// The source digest anchors the animal roster and the typed edit list.
// Never fall back to residents, display names or filtered list indices.
(() => {
  'use strict';
  const kinds={pet_hp:'宠物',monster_hp:'怪物',animal_hp:'其他生物'};
  const valued=n=>Number.isFinite(n)&&Math.fround(n)===n&&n>=0&&n<=1e6;
  const eligible=p=>p.on_map&&p.hp>0;
  const amount=n=>n===null?'未知':String(+n.toPrecision(6));
  const count=n=>Number.isSafeInteger(n)&&n>=0&&n<=100000;
  const label=f=>Object.hasOwn(kinds,f);
  const error=()=>{throw Error('生物类别、生命值或所选记录与当前存档不一致，请重新核对。');};
  const expected=(current,cap,pct)=>pct===null?0:Math.max(current,Math.fround(cap*pct/100));
  function verify(data,size,prior,action,before,after,result){
    if(!data){
      if(action||[...after.values()].some(e=>label(e.field)))error();
      return new Map();
    }
    const {rows,total,unclassified}=data;
    if(!count(total)||!count(unclassified)||!Array.isArray(rows)||rows.length+unclassified!==total)error();
    const byId=new Map();
    for(const p of rows){
      if(!p||!label(p.field)||!Number.isInteger(p.serial)||p.serial<1||p.serial>=4294967295||
         byId.has(p.serial)||typeof p.id!=='string'||!/^[-.\w]+$/.test(p.id)||typeof p.name!=='string'||!p.name||
         !Number.isSafeInteger(p.col)||!Number.isSafeInteger(p.row)||
         p.on_map!==(p.col>=0&&p.row>=0&&p.col<size[0]&&p.row<size[1])||
         (p.hp===null?p.max_hp!==null:!p.on_map||!valued(p.hp)||!valued(p.max_hp)||p.hp>p.max_hp||!p.max_hp))error();
      byId.set(p.serial,p);
    }
    if(prior&&JSON.stringify(prior)!==JSON.stringify(data))error();
    for(const e of after.values()){
      if(!label(e.field))continue;
      const p=byId.get(e.serial);
      if(!p||p.field!==e.field||p.hp!==e.before||!eligible(p)||e.after>p.max_hp)error();
    }
    if(!action)return byId;
    const selected=action.all?rows.filter(p=>p.field===action.field):action.serials.map(n=>byId.get(n));
    if(selected.some(p=>!p||p.field!==action.field)||new Set(selected).size!==selected.length||!selected.length)error();
    let changed=0,unchanged=0;
    const skip=[],targets=new Map(before);
    for(const p of selected){
      if(!eligible(p)){skip.push(p.serial);continue;}
      const key=p.field+'/'+p.serial;
      const current=before.get(key)?.after??p.hp;
      const goal=expected(current,p.max_hp,action.percent);
      if(current===goal)unchanged++;
      else{
        targets.set(key,{field:p.field,serial:p.serial,before:p.hp,after:goal});changed++;
      }
    }
    if(result?.changed!==changed||result.unchanged!==unchanged||!Array.isArray(result.skipped)||
       result.skipped.length!==skip.length||result.skipped.some((v,i)=>v.serial!==skip[i])||targets.size!==after.size)error();
    for(const [key,e] of targets){
      const a=after.get(key);
      if(!a||a.before!==e.before||a.after!==e.after)error();
    }
    return byId;
  }

  function panel({host,escape,send}){
    const chosen=new Set();
    let field='pet_hp',query='',percent='100',filter='all',all=false,page=0,paint=null,controls=null;
    const size=36;
    const reset=()=>{chosen.clear();all=false;};
    const el=k=>host.querySelector('#sv-'+k);
    function render(data,edits){
      const content=el('panel');
      if(!content||!data)return;
      const groups=Object.entries(kinds).map(([k,title])=>[k,title,data.rows.filter(p=>p.field===k)]);
      const rows=groups.find(([k])=>k===field)[2];
      const pets=field==='pet_hp';
      const planned=new Map(edits.filter(e=>e.field===field).map(e=>[e.serial,e.after]));
      const value=p=>planned.get(p.serial)??p.hp;
      const can=p=>eligible(p)&&(pets?value(p)<p.max_hp:value(p)>0);
      const active=new Set(rows.filter(can).map(p=>p.serial));
      for(const id of chosen)if(!active.has(id))chosen.delete(id);
      content.innerHTML=`<div class="sb-row">
        <div class="segmented">${groups.map(([k,title,a])=>`<button data-sv-kind="${k}" aria-pressed="${k===field}" class="${k===field?'active':''}">${title} · ${a.length}</button>`).join('')}</div>
        <input type="search" aria-label="查找生物" id="sv-query" placeholder="名称、类型或 #序号">
        <select id="sv-filter" aria-label="筛选生命状态"><option value="all">全部记录</option><option value="ready">可调整</option>
          <option value="changed">已调整</option><option value="protected">保留</option></select>
      </div>
      <div id="sv-scroll"><table class="v2-table"><thead><tr><th>选择</th><th>名称和序号</th><th>格坐标</th>
        <th>原生命 / 上限</th><th>副本生命</th><th>状态</th></tr></thead><tbody></tbody></table></div>
      <div class="sb-row sv-pages"><button class="btn" id="sv-prev">上一页</button><span id="sv-page"></span><button class="btn" id="sv-next">下一页</button>
        <span id="sv-summary" class="help"></span><button class="btn soft" id="sv-visible">勾选本页</button><button class="btn" id="sv-clear">清除选择</button></div>
      <div class="sb-row sv-actions"><select aria-label="应用范围" id="sv-scope"><option value="picked">仅勾选项</option><option value="all">本类全部 ${rows.length} 条（含筛选外）</option></select>
        ${pets?'<label>恢复至 <input id="sv-percent" type="number" min="1" max="100" step="1"> %</label>':''}
        <span class="help" id="sv-goal"></span><button class="btn soft" id="sv-apply">${pets?'暂存恢复':'暂存生命归零'}</button></div>`;
      el('query').value=query;el('filter').value=filter;el('scope').value=all?'all':'picked';
      if(pets)el('percent').value=percent;
      let visible=[],slice=[];
      controls=()=>{
        const pct=pets?Number(percent):null;
        const ok=!pets||Number.isInteger(pct)&&pct>=1&&pct<=100;
        const targets=rows.filter(p=>all||chosen.has(p.serial));
        const changed=ok?targets.filter(p=>can(p)&&expected(value(p),p.max_hp,pct)!==value(p)).length:0;
        el('goal').textContent=!ok?'请输入 1 至 100 的整数':targets.length?'将调整 '+changed+' 条 · 保留 '+(targets.length-changed)+' 条':'先手选，或明确选择整类';
        const additional=targets.filter(p=>!planned.has(p.serial)&&can(p)&&ok&&expected(value(p),p.max_hp,pct)!==value(p)).length;
        const limit=additional+edits.filter(e=>label(e.field)).length>4096;
        if(limit)el('goal').textContent='生物变更超过 4096 条，请缩小范围';
        el('apply').disabled=!changed||limit;
        el('prev').disabled=page<=0;el('next').disabled=(page+1)*size>=visible.length;
        el('clear').disabled=!chosen.size&& !all;
        el('visible').disabled=all||!slice.some(p=>can(p)&&!chosen.has(p.serial));
        for(const b of content.querySelectorAll('[data-sv-id]')){
          const p=slice.find(p=>p.serial===Number(b.dataset.svId));
          b.checked=all?can(p):chosen.has(p.serial);
          b.disabled=all||!can(p);
        }
        const off=chosen.size-visible.filter(p=>chosen.has(p.serial)).length;
        el('summary').textContent='已选 '+(all?'整类':chosen.size+' 条')+(!all&&off?'（筛选外 '+off+'）':'')+' · 未分类保留 '+data.unclassified+' 条';
      };
      paint=()=>{
        const q=query.trim().toLowerCase();
        visible=rows.filter(p=>(filter==='all'||(filter==='ready'?can(p):filter==='changed'?planned.has(p.serial):!can(p)))&&
          (q.startsWith('#')?q==='#'+p.serial:(p.name+' '+p.id+' '+p.serial).toLowerCase().includes(q)));
        const pages=Math.max(1,Math.ceil(visible.length/size));page=Math.min(page,pages-1);
        slice=visible.slice(size*page,size*(page+1));
        el('page').textContent=(page+1)+' / '+pages+' · '+visible.length+' 条';
        el('scroll').querySelector('tbody').innerHTML=slice.map(p=>{
          const state=!p.on_map?'图外':p.hp===null?'未确认':!p.hp?'已归零':planned.has(p.serial)?'已暂存':!can(p)?'已满':'可调整';
          return `<tr><td><input type="checkbox" aria-label="选择 #${p.serial}" data-sv-id="${p.serial}"></td>
            <td title="${escape(p.id)}">${escape(p.name)} · #${p.serial}</td><td>${p.col}, ${p.row}</td>
            <td>${amount(p.hp)} / ${amount(p.max_hp)}</td><td>${amount(value(p))}</td>
            <td class="${planned.has(p.serial)?'green':''}">${state}</td></tr>`;
        }).join('')||'<tr><td colspan="6" class="empty-state">'+(rows.length?'没有符合条件的记录':'该存档没有这类生物')+'</td></tr>';
        el('scroll').scrollTop=0;controls();
      };
      for(const b of content.querySelectorAll('[data-sv-kind]'))b.onclick=()=>{
        if(b.dataset.svKind===field)return;
        field=b.dataset.svKind;reset();query='';filter='all';page=0;render(data,edits);
      };
      el('query').oninput=e=>{query=e.target.value;page=0;paint();};
      el('filter').onchange=e=>{filter=e.target.value;page=0;paint();};
      el('scope').onchange=e=>{all=e.target.value==='all';controls();};
      if(pets)el('percent').oninput=e=>{percent=e.target.value;controls();};
      el('scroll').onchange=e=>{
        const id=Number(e.target.dataset.svId);
        if(e.target.checked)chosen.add(id);else chosen.delete(id);
        controls();
      };
      el('visible').onclick=()=>{for(const p of slice)if(can(p))chosen.add(p.serial);controls();};
      el('clear').onclick=()=>{reset();el('scope').value='picked';controls();};
      el('prev').onclick=()=>{page--;paint();};el('next').onclick=()=>{page++;paint();};
      el('apply').onclick=()=>{
        if(el('apply').disabled)return;
        send({field,all,percent:pets?Number(percent):null,serials:all?null:[...chosen].sort((a,b)=>a-b)});
      };
      paint();
    }
    return {render,reset,controls:()=>{if(el('panel')&&controls)controls();}};
  }
  window.CTWSavedHealth={verify,panel,label};
})();
