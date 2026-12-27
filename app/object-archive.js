// Review exported visible anchors offline. The files are never an instruction
// to edit, and a position and count cannot establish instance identity.
(() => {
  'use strict';
  const current='ctw-object-review/2',legacy='ctw-object-review/1',pair='ctw-room-pair/1',disk='ctw-save-object-plan/1';
  const counted='ctw-object-review/3',individual='individual_copy_counts';
  const roles={target:'方案目标',origin:'复制来源',shared:'同格其他',inside:'选区内',outside:'选区外'};
  const key=a=>JSON.stringify([a.id,a.col,a.row]);
  const valid=n=>Number.isSafeInteger(n)&&n>=0;
  const ensure=v=>{if(!v)throw Error('对象清单、后续全图或统计结果不一致。');};
  const counts=all=>{
    const map=new Map();
    for(const a of all){const k=key(a);map.set(k,(map.get(k)||0)+1);}
    return map;
  };
  function checkCounts(plan,r,before){
    const {source,copies,action,area:a,expected}=plan.projection,points=plan.scope===individual;
    ensure((points||plan.scope==='anchor_counts')&&r.scope===plan.scope&&r.can_apply===false&&
      plan.read_only===true&&plan.executed===false&&source.length>0&&source.length<=(points?32:512)&&
      expected.length===r.projected&&source.every(o=>o.col>=a.left&&o.col<=a.right&&o.row>=a.top&&o.row<=a.bottom));
    for(const [k,n] of counts(source))ensure(n<=(before.get(k)||0));
    if(action.kind==='remove')return ensure(!points&&!copies.length);
    const occupied=new Set(plan.before.map(o=>o.row*r.width+o.col));
    const x0=Math.min(...source.map(o=>o.col)),y0=Math.min(...source.map(o=>o.row));
    ensure(copies.length===source.length&&(!points||copies[0].col===action.left&&copies[0].row===action.top));
    copies.forEach((o,i)=>{
      const from=source[i],cell=o.row*r.width+o.col;
      ensure(o.id===from.id&&valid(o.col)&&o.col<r.width&&valid(o.row)&&o.row<r.height&&!occupied.has(cell)&&
        key(expected[plan.before.length+i])===key(o)&&
        (points||o.col===action.left+from.col-x0&&o.row===action.top+from.row-y0));
      occupied.add(cell);
    });
  }
  function checked(plan,later,r){
    const isRoom=plan.format===pair,old=plan.format===legacy,fromDisk=plan.format===disk;
    const src=isRoom?plan.after.baseline.world:plan,projection=plan.projection;
    const a=isRoom?plan.after.baseline.outline.area:projection.area;
    const action=isRoom?'remove':projection.action.kind;
    const stamp=isRoom?plan.after.captured_ms:plan.captured_ms??null;
    const signature=isRoom?plan.revision:plan.sha256??null;
    ensure([counted,current,legacy,pair,disk].includes(plan.format)&&r.format===plan.format&&r.read_only===true&&r.executed===false&&
      r.can_apply!==true&&r.key==null&&
      r.can_delete===false&&r.same_instances_confirmed===false&&r.same_world_confirmed===false&&r.captured_ms===stamp&&
      r.sha256===signature&&r.latest_sha256===later.sha256&&later.format==='ctw-world-observation/1'&&
      r.latest_ms===later.captured_ms&&valid(r.latest_ms)&&r.latest_ms>0&&
      (old?stamp===null&&signature===null:valid(stamp)&&r.latest_ms>stamp&&/^[a-f0-9]{64}$/.test(signature))&&
      /^[a-f0-9]{64}$/.test(r.latest_sha256)&&r.width===src.width&&r.height===src.height&&
      r.width===later.world.width&&r.height===later.world.height&&
      ['left','top','right','bottom'].every(k=>a[k]===r.area[k])&&r.action===action&&['remove','copy'].includes(action));
    const before=counts(isRoom?src.objects:plan.before);
    let selected;
    if(isRoom){
      const was=counts(plan.before.world.objects);
      selected=plan.after.baseline.outline.objects.filter(o=>!was.has(key(o))&&before.get(key(o))===1);
    }else selected=projection.source;
    const origin=new Set(selected.map(key)),targets=action==='copy'?projection.copies:selected;
    const wanted=counts(targets);
    if(fromDisk){
      const ids=plan.selected;
      ensure(plan.read_only===true&&plan.executed===false&&plan.outside===0&&valid(plan.moving)&&
        /^[a-f0-9]{64}$/.test(plan.source_sha256)&&Array.isArray(ids)&&ids.length===selected.length&&
        ids.length<=512&&ids.every((n,i)=>valid(n)&&n<plan.before.length&&(!i||ids[i-1]<n)&&key(plan.before[n])===key(selected[i]))&&
        (action!=='copy'||wanted.size===targets.length));
    }else if(plan.format===counted)checkCounts(plan,r,before);
    else ensure(origin.size===selected.length&&wanted.size===selected.length&&selected.every(o=>before.get(key(o))===1));
    const rows=verifyRows(r,action,selected,targets,isRoom?src.objects:plan.before,later.world.objects);
    if(plan.format!==counted||plan.scope!==individual)return rows;
    // The comparison is grouped by anchor. Restore the original picking order for the targets.
    const byTarget=new Map(rows.filter(v=>v.role==='target').map(v=>[key(v.o),v]));
    return targets.map((o,i)=>{
      const v=byTarget.get(key(o)),from=selected[i];
      ensure(v);
      v.from='第 '+(i+1)+' 项 · 来源 '+from.col+','+from.row;
      return v;
    }).concat(rows.filter(v=>v.role!=='target'));
  }

  // Both a recorded observation and a selected save must account for every
  // position and every duplicate. The server totals alone cannot prove this.
  function verifyRows(r,action,selected,targets,original,latest){
    const c=r.check,a=r.area,before=counts(original),after=counts(latest);
    const origin=new Set(selected.map(key)),wanted=counts(targets);
    const shared=new Set([...targets,...selected].map(o=>o.row*r.width+o.col));
    ensure(wanted.size===c.targets&&wanted.size>0&&targets.length===selected.length&&Array.isArray(c.rows));
    const observed=new Set();
    let yes=0,no=0,repeated=0,lost=0,added=0,n0=0,n1=0,n2=0;
    const rows=c.rows.map(row=>{
      const {anchor:o,role,before:x,expected:y,actual:z}=row,k=key(o);
      ensure(typeof o.id==='string'&&o.id&&valid(o.col)&&o.col<r.width&&valid(o.row)&&o.row<r.height&&
        !observed.has(k)&&[x,y,z].every(valid)&&(x||y||z)&&x===(before.get(k)||0)&&z===(after.get(k)||0));
      observed.add(k);
      const expected=wanted.has(k)?'target':origin.has(k)?'origin':shared.has(o.row*r.width+o.col)?'shared':
        o.col>=a.left&&o.col<=a.right&&o.row>=a.top&&o.row<=a.bottom?'inside':'outside';
      const delta=wanted.get(k)||0;
      ensure(role===expected&&y===(action==='copy'?x+delta:x-delta)&&
        (!delta||action!=='copy'||(x===0&&delta===1)));
      n0+=x;n1+=y;n2+=z;
      let text;
      if(role==='target'){
        if(x>y&&z<y)lost+=y-z;
        if(y===z){yes++;text=action==='copy'?'落点有 1 个':y?'原位保留 '+y+' 个':'原位未见';}
        else if(x===z){no++;text=action==='copy'?'落点未见':'原位仍在';}
        else{repeated++;text=z<y?'少于应保留数量':x>1&&z<x?'原位多留 '+(z-y)+' 个':'同格重复';}
      }else{
        lost+=Math.max(x-z,0);added+=Math.max(z-x,0);
        text=x===z?'数量不变':x>z?'减少 '+(x-z):'增加 '+(z-x);
      }
      return {o,x,y,z,role,text,diff:y!==z,position:o.col+','+o.row};
    });
    ensure(n0===r.before&&n1===r.projected&&n2===r.actual&&n0===original.length&&
      n2===latest.length&&yes===c.matched&&no===c.unchanged&&repeated===c.repeated&&
      yes+no+repeated===wanted.size&&lost===c.protected_loss&&added===c.protected_gain);
    return rows.sort((a,b)=>(b.role==='target')-(a.role==='target')||(b.y!==b.z)-(a.y!==a.z)||a.o.row-b.o.row||a.o.col-b.o.col||a.o.id.localeCompare(b.o.id));
  }

  function reviewSerials(layout,r,rows){
    const changes=r.changes;
    ensure(changes?.ok===true&&window.CTWObjectDelta.valid(changes,r.width,r.height)&&
      changes.before_count===layout.total&&changes.after_count===r.total);
    function group(anchors,serials){
      ensure(Array.isArray(serials)&&serials.length===anchors.length&&new Set(serials).size===serials.length);
      const groups=new Map();
      for(const [i,a] of anchors.entries()){
        const n=serials[i],k=key(a);
        ensure(valid(n)&&n>0&&n<4294967295);
        if(!groups.has(k))groups.set(k,[]);
        groups.get(k).push(n);
      }
      for(const list of groups.values())list.sort((a,b)=>a-b);
      return groups;
    }
    const original=group(r.original_anchors,r.original_serials),latest=group(r.actual_anchors,r.actual_serials);
    const selected=new Set(layout.rows.map(o=>o.position.serial));
    ensure(layout.rows.every(o=>r.original_serials[o.record]===o.position.serial));
    const delta=new Map(changes.rows.filter(o=>o.on_map&&!o.moving).map(o=>[key(o),o]));
    const same=(a,b)=>a.length===b.length&&a.every((n,i)=>n===b[i]);
    let alerts=0;
    for(const v of rows){
      const k=key(v.o),a=original.get(k)||[],b=latest.get(k)||[],change=delta.get(k);
      ensure(change?same(change.before,a)&&same(change.after,b):same(a,b));
      if(change)delta.delete(k);
      v.ids=[...new Set([...a,...b])];
      const picked=a.filter(n=>selected.has(n));
      if(!change&&!picked.length)continue;
      const ids=list=>list.length?list.map(n=>'#'+n).join('、'):'无';
      const marker=change?window.CTWObjectDelta.markerNote(change):'';
      v.detail=[picked.length?'选中来源 '+ids(picked):'','原档 '+ids(a),'所选文件 '+ids(b),marker].filter(Boolean);
      if(v.x===v.z&&change){
        alerts++;v.diff=true;v.text=marker?'同号标记变化':'同格序号变化';
      }
    }
    ensure(!delta.size);
    return alerts;
  }

  const table=column=>`<div id="oa-body" hidden>
        <div id="oa-totals"></div><div class="oa-controls">
          <select id="oa-mode" aria-label="结果筛选"><option value="focus">目标及其他变化</option>
            <option value="miss">与方案不同</option><option value="other">未选对象变化</option><option value="all">全部锚点</option></select>
          <select id="oa-role" aria-label="范围筛选"><option value="all">全部范围</option>
            ${Object.entries(roles).map(([k,v])=>`<option value="${k}">${v}</option>`).join('')}</select>
          <input id="oa-search" type="search" placeholder="名称、标识或坐标 x,y" aria-label="搜索对象">
          <span id="oa-page"></span><button class="btn" id="oa-prev">上一页</button><button class="btn" id="oa-next">下一页</button>
        </div>
        <div class="oa-scroll"><table class="v2-table"><thead><tr><th>范围</th><th>独立对象</th><th>坐标</th>
          <th>原始</th><th>方案</th><th>${column}</th><th>结果</th></tr></thead><tbody></tbody></table></div>
      </div>`;
  function viewer(host,escape){
    const el=k=>host.querySelector('#oa-'+k);
    let all=[],list=[],page=0;
    function draw(){
      const size=50;
      el('prev').disabled=page===0;el('next').disabled=(page+1)*size>=list.length;
      el('page').textContent=list.length+' 条 · '+(page+1)+' / '+Math.max(1,Math.ceil(list.length/size));
      host.querySelector('tbody').innerHTML=list.slice(page*size,(page+1)*size).map(v=>`<tr data-oa-role="${v.role}" class="${v.diff?'oa-diff':''}">
        <td>${roles[v.role]}</td><td>${escape(v.name)}${v.name!==v.o.id?`<small>${escape(v.o.id)}</small>`:''}
          ${v.from?`<small>${escape(v.from)}</small>`:''}
          ${v.detail?`<details><summary>记录明细</summary>${v.detail.map(t=>`<small>${escape(t)}</small>`).join('')}</details>`:''}</td>
        <td>${v.position}</td><td>${v.x}</td><td>${v.y}</td><td>${v.z}</td><td>${v.text}</td></tr>`).join('')||
        '<tr><td colspan="7" class="empty-state">没有符合条件的对象</td></tr>';
      host.querySelector('.oa-scroll').scrollTop=0;
    }
    function filter(){
      const q=el('search').value.toLowerCase().trim().replaceAll('，',',').replace(/\s*,\s*/g,',');
      const role=el('role').value,mode=el('mode').value;
      list=all.filter(v=>(role==='all'||v.role===role)&&
        (mode==='all'||mode==='focus'&&v.role==='target'||v.diff&&(mode!=='other'||v.role!=='target'))&&
        (!q||(/^#\d+$/.test(q)&&v.ids?v.ids.includes(Number(q.slice(1))):/^\d+,\d+$/.test(q)?q===v.position:(v.name+' '+v.o.id).toLowerCase().includes(q))));
      page=0;draw();
    }
    el('mode').onchange=filter;el('search').oninput=filter;
    el('role').onchange=()=>{if(el('mode').value==='focus'&&!['target','all'].includes(el('role').value))el('mode').value='all';filter();};
    el('prev').onclick=()=>{if(page){page--;draw();}};
    el('next').onclick=()=>{if((page+1)*50<list.length){page++;draw();}};
    return {
      clear(){
        el('body').hidden=true;host.querySelector('tbody').replaceChildren();all=[];list=[];
      },
      show(rows,c,objectLabel){
        all=rows;
        for(const v of all)v.name=objectLabel(v.o.id)||v.o.id;
        el('totals').textContent='目标位置 '+c.targets+' · 数量符合 '+c.matched+' · 与原值相同 '+c.unchanged+' · 其他数量 '+c.repeated+
           '　未选对象减少 '+c.protected_loss+' · 增加 '+c.protected_gain;
        el('mode').value='focus';el('role').value='all';el('search').value='';
        el('body').hidden=false;filter();
      }
    };
  }

  window.CTWObjectArchive=({dialog,invoke,escape,objectLabel})=>{
    dialog('对比对象变化',`<section id="object-archive">
      <p class="oa-intro">例如，查看生成的龙蛋在重进存档后还剩几枚。请使用同一世界前后两次导出的 JSON 文件。</p>
      <div class="oa-files"><button class="btn" id="oa-source">1　选择之前的清单…</button>
        <input hidden type="file" id="oa-source-file" accept=".json,application/json"><span id="oa-source-label">未选择</span>
        <button class="btn" id="oa-later">2　选择之后的全图…</button>
        <input hidden type="file" id="oa-later-file" accept=".json,application/json"><span id="oa-later-label">未选择</span>
        <button class="btn primary" id="oa-check" disabled>对比数量</button></div>
      <div id="oa-note" role="status">第一份可用选区对象清单、存档对象方案或结构生成对照。第二份请在稍后进入「结构工作台」，点击「保存全图基准」。</div>
      ${table("后续")}
      <div class="help">只比较同一坐标、同一种对象的数量。相同数量无法证明是原来的对象。这里只读文件，不会修改游戏或存档。</div>
    </section>`);
    const host=document.getElementById('object-archive'),el=k=>host.querySelector('#oa-'+k);
    const active=()=>host.isConnected,keys=['source','later'],files={};
    const say=(message,warn=false)=>{el('note').textContent=message;el('note').classList.toggle('gold',warn);};
    const view=viewer(host,escape);
    let busy=false;
    function controls(){
      el('check').disabled=busy||keys.some(k=>!files[k]);
      for(const k of keys)el(k).disabled=el(k+'-file').disabled=busy;
    }
    for(const k of keys){
      const picker=el(k+'-file');
      el(k).onclick=()=>picker.click();
      picker.onchange=()=>{
        const file=picker.files?.[0];picker.value='';
        if(!file||busy||!active())return;
        const limit=k==='source'?48:24;
        const valid=file.size>0&&file.size<=limit*1024*1024&&/\.json$/i.test(file.name);
        files[k]=valid?file:null;
        el(k+'-label').textContent=el(k+'-label').title=valid?file.name:'未选择';
        view.clear();
        controls();
        if(!valid)say('请选择不超过 '+limit+' MB 的 JSON 文件。',true);
        else say(el('check').disabled?(files.source?'下一步，选择稍后用「保存全图基准」导出的 JSON。':'还需选择之前的对象清单或结构生成对照。'):'两份记录已选好，点击「对比数量」查看哪些位置有变化。');
      };
    }
    el('check').onclick=async()=>{
      if(!active()||busy||keys.some(k=>!files[k]))return;
      busy=true;controls();el('body').hidden=true;say('正在核对两份记录及目标位置…');
      try{
        const [document,latest]=await Promise.all(keys.map(k=>files[k].text()));
        if(!active())return;
        const result=await invoke('compare_object_archive',{document,latest});
        if(!active())return;
        if(!result?.ok)throw Error(result?.error||'无法核对对象清单。');
        const all=checked(JSON.parse(document),JSON.parse(latest),result);
        const c=result.check,old=result.format===legacy;
        const label=result.scope===individual?'逐个选点复制方案':result.format===pair?'生成对照中的新增匹配对象':
          (result.format===disk?'存档固定对象 · ':'')+(result.action==='copy'?'复制方案':'移除方案');
        say(label+' · 全图 '+result.before+' → 方案 '+result.projected+' · 后续 '+result.actual+
           (old?'。旧清单缺少时间和摘要，无法确认采样顺序。':'。记录时间与摘要已核对。')+
           (result.format===counted?'同格同类仅核对数量，无法确认重进后是同一实例。':''),old);
        view.show(all,c,objectLabel);
      }catch(e){if(active()){el('body').hidden=true;say(String(e?.message||e),true);}}
      finally{busy=false;if(active())controls();}
    };
  };

  window.CTWObjectArchive.layout=(host,layout,r,file,back,titleText='复制布局')=>{
    const a=r?.area,original=r?.original_anchors,latest=r?.actual_anchors;
    const total=(o,n)=>[o.total,o.moving,o.outside].every(valid)&&o.total<=20000&&o.total===n+o.moving+o.outside;
    ensure(r?.sha256===file.sha256&&r.same_world_confirmed===false&&r.same_instances_confirmed===false&&
      r.width===layout.width&&r.height===layout.height&&r.before===layout.fixed&&
      Array.isArray(original)&&Array.isArray(latest)&&r.actual===latest.length&&
      total(layout,original.length)&&total(r,latest.length)&&a&&r.names);
    const anchor=(o,[col,row])=>({id:o.id,col,row});
    const selected=layout.rows.map(o=>anchor(o,o.from)),targets=layout.rows.map(o=>anchor(o,o.to));
    const xs=selected.map(v=>v.col),ys=selected.map(v=>v.row);
    const sources=new Set(layout.rows.map(o=>o.record)),cells=new Set(selected.map(v=>v.row*r.width+v.col));
    ensure(a.left===Math.min(...xs)&&a.right===Math.max(...xs)&&a.top===Math.min(...ys)&&a.bottom===Math.max(...ys)&&
      layout.rows.every((o,i)=>key(original[o.record])===key(selected[i]))&&
      original.filter((v,i)=>!sources.has(i)&&cells.has(v.row*r.width+v.col)).length===layout.shared);
    const all=verifyRows(r,'copy',selected,targets,original,latest);
    ensure(all.every(v=>Object.hasOwn(r.names,v.o.id)&&typeof r.names[v.o.id]==='string'));
    const alerts=reviewSerials(layout,r,all);
    all.sort((a,b)=>(b.role==='target')-(a.role==='target')||b.diff-a.diff);
    host.id='object-archive';
    host.className='ss-observation';
    host.innerHTML='<div class="sp-line sp-head"><strong></strong><button class="btn" id="sc-back">返回副本槽</button></div>'+
      '<div id="oa-note"></div>'+table('所选文件')+
      '<div class="help">按同名同格统计。记录明细可查原位序号及标记变化。请核实世界和时间，不能确认实例身份、归属或重进结果。</div>';
    const title=host.querySelector('strong');
    title.title=title.textContent='对照'+titleText+' · '+file.name;
    host.querySelector('#oa-note').textContent='原档 → 所选文件 · 固定锚点 '+r.before+' → '+r.actual+
      '　不计入落点的移动对象 '+layout.moving+' → '+r.moving+'，图外对象 '+layout.outside+' → '+r.outside+'。';
    const node=document.createElement('span');
    const escape=text=>{node.textContent=text;return node.innerHTML;};
    viewer(host,escape).show(all,r.check,id=>r.names[id]);
    host.querySelector('#oa-search').placeholder='名称、坐标或 #序号';
    if(alerts)host.querySelector('#oa-totals').textContent+='　数量相同但记录有异 '+alerts+' 组';
    host.querySelector('#sc-back').onclick=back;
  };
})();
