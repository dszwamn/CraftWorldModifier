// Inspect a third observation against an archived before/after pair.
// Only files selected in this dialog participate. No current-world state.
(() => {
  'use strict';
  const empty=65535,limit=50;
  const count=n=>Number.isSafeInteger(n)&&n>=0;
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const ensure=value=>{if(!value)throw Error('三次记录的来源、坐标或统计不一致，请重新选择文件。');};
  const pos=o=>JSON.stringify([o.col,o.row,o.id]);
  const coords=['left','top','right','bottom'];
  const material=(world,id)=>id===empty?'':world.materials[id];
  function details(pair,raw,now,result,objectLabel){
    const info=pair.info,c=pair.changes,a=info.area,d=result?.check,t=result?.latest;
    ensure(result?.read_only===true&&result.can_delete===false&&result.same_world_confirmed===false&&
      result.pid==null&&result.signature==null&&result.revision===pair.revision&&raw.revision===pair.revision&&
      result.prior===pair.before.sha256&&result.observed===info.sha256&&
      raw.before?.sha256===result.prior&&raw.after?.sha256===result.observed&&
      now.format==='ctw-world-observation/1'&&hash(now.sha256)&&t?.sha256===now.sha256&&
      count(t.captured_ms)&&t.captured_ms===now.captured_ms&&t.captured_ms>info.captured_ms&&
      t.width===info.width&&t.height===info.height&&coords.every(k=>a[k]===result.area?.[k])&&d);
    const worlds=[raw.before.world,raw.after.baseline.world,now.world];
    const size=t.width*t.height;
    ensure(worlds.every(w=>w.width===t.width&&w.height===t.height&&Array.isArray(w.tiles)&&
      w.tiles.length===size&&Array.isArray(w.objects)&&w.materials)&&t.objects===now.world.objects.length);
    const {added_layers,added_objects,protected_layers,protected_objects,nearby_layers,nearby_objects}=d;
    ensure([added_layers,added_objects,protected_layers,protected_objects,nearby_layers,nearby_objects].every(Array.isArray)&&
      [d.retained,d.emptied,d.replaced,d.present,d.absent,d.repeated,d.distant_cells,d.distant_populated,d.distant_extra,d.distant_missing].every(count)&&
      added_layers.length===c.added&&added_objects.length===c.added_objects.length&&
      d.distant_cells<=size&&d.distant_populated<=size&&result.distant_limit===Math.floor(d.distant_populated/1000)&&
      result.comparable===(d.distant_populated>0&&d.distant_cells<=result.distant_limit));
    const seen=new Set(),width=a.right-a.left+1,targets=new Set();
    const nearby=(x,y)=>x>=a.left-1&&x<=a.right+1&&y>=a.top-1&&y<=a.bottom+1;
    for(const [i,side] of c.layers)
      targets.add(((a.top+Math.floor(i/width))*t.width+a.left+i%width)*2+side);
    const counts=[0,0,0,0,0,0],items=[];
    const item=(type,scope,x,y,title,vals,description)=>{
      items.push({type,scope,x,y,title,vals,description});
    };
    for(const [bucket,rows] of [added_layers,protected_layers,nearby_layers].entries()){
      for(const row of rows){
        ensure(Array.isArray(row)&&row.length===6&&row.every(count));
        const [x,y,side,old,,nowId]=row,i=y*t.width+x,k=i*2+side;
        ensure(x<t.width&&y<t.height&&side<2&&nearby(x,y)&&!seen.has(k));
        seen.add(k);
        ensure((bucket===2)===!targets.has(k)&&(bucket===2||(bucket===0)===(old===empty)));
        const names=worlds.map((w,n)=>{
          const id=row[n+3];
          ensure(w.tiles[i]?.[side]===id);
          const name=material(w,id);
          ensure(typeof name==='string'&&(id===empty||name.length));
          return name;
        });
        const same=names[1].toLowerCase()===names[2].toLowerCase();
        if(bucket!==0)ensure(!same);
        const which=same?0:nowId===empty?1:2;
        if(bucket===0)counts[which]++;
        item('layer',bucket===0?['remain','gone','changed'][which]:bucket===1?'protected':'nearby',
          x,y,side?'内层':'前景',names.map(n=>n||'空白'),
          bucket===0?['同材质仍在','已清空','材质已变'][which]:bucket===1?'原有层变化':'附近层变化');
      }
    }
    // An incomplete reply must not hide losses in other layers, at the
    // edge of the room, or among same-cell neighbours.
    let distant=0,filled=0;
    for(let i=0;i<size;i++){
      const local=nearby(i%t.width,Math.floor(i/t.width)),mid=worlds[1].tiles[i],end=worlds[2].tiles[i];
      let changed=false;
      for(let side=0;side<2;side++){
        if(material(worlds[1],mid[side]).toLowerCase()===material(worlds[2],end[side]).toLowerCase())continue;
        if(local)ensure(seen.has(2*i+side));
        else changed=true;
      }
      if(changed)distant++;
      if(!local&&(mid[0]!==empty||mid[1]!==empty))filled++;
    }
    ensure(distant===d.distant_cells&&filled===d.distant_populated);
    const hist=worlds.map(w=>{
      const map=new Map();
      for(const o of w.objects){const k=pos(o);map.set(k,(map.get(k)||0)+1);}
      return map;
    });
    const known=new Set(c.added_objects.map(pos)),required=new Set([...c.matched_objects,...c.duplicate_objects].map(pos));
    for(const [bucket,rows] of [added_objects,protected_objects,nearby_objects].entries()){
      for(const row of rows){
        ensure(Array.isArray(row)&&row.length===4);
        const [o,old,mid,end]=row,k=pos(o);
        ensure(typeof o.id==='string'&&count(o.col)&&count(o.row)&&nearby(o.col,o.row)&&!seen.has(k));
        seen.add(k);
        ensure(hist.every((map,n)=>(map.get(k)||0)===row[n+1])&&(bucket===0)===known.has(k)&&
          (bucket===1)===required.has(k)&&(bucket===0?old===0&&mid===1:mid!==end));
        const which=end===1?3:end===0?4:5;
        if(bucket===0)counts[which]++;
        const label=objectLabel(o.id);
        item('object',bucket===0?['remain','gone','changed'][which-3]:bucket===1?'protected':'nearby',o.col,o.row,
          label&&label!==o.id?label+' · '+o.id:o.id,[old,mid,end].map(n=>n+' 个'),
          bucket===0?['同名同格仍在','原位未见','同格有重复'][which-3]:bucket===1?'原有对象变化':'附近对象变化');
      }
    }
    let lost=0,extra=0;
    for(const key of new Set([...hist[1].keys(),...hist[2].keys()])){
      const diff=(hist[2].get(key)||0)-(hist[1].get(key)||0);
      if(!diff)continue;
      const [x,y]=JSON.parse(key);
      if(nearby(x,y))ensure(seen.has(key));
      else if(diff<0)lost-=diff;
      else extra+=diff;
    }
    ensure(lost===d.distant_missing&&extra===d.distant_extra);
    ensure(counts.every((v,n)=>v===[d.retained,d.emptied,d.replaced,d.present,d.absent,d.repeated][n]));
    return items;
  }
  function render({dialog,escape,showPair},pair,report,items){
    const d=report.check;
    const tagged=(n,label)=>`<strong>${n}</strong> ${label}`;
    const caption=n=>escape(new Date(n).toLocaleString()+'.'+String(n%1000).padStart(3,'0'));
    const kept=d.protected_layers.length+d.protected_objects.length;
    const nearby=d.nearby_layers.length+d.nearby_objects.length;
    const scopes=[['issues','需查看'],['remain','仍在'],['changed','材质变化或重复'],['protected','原有内容变化'],
      ['nearby','附近变化'],['gone','清空或原位未见'],['all','全部记录']];
    const rank={remain:0,changed:1,protected:2,nearby:3,gone:4};
    items.sort((a,b)=>rank[a.scope]-rank[b.scope]||(a.type===b.type?0:a.type==='object'?-1:1)||a.y-b.y||a.x-b.x);
    const countOf=scope=>items.filter(x=>matches(x,scope)).length;
    function matches(x,scope){return scope==='all'||(scope==='issues'?x.scope!=='gone':x.scope===scope);}
    const caution=!report.comparable?'远处方块变化较多或缺少参照，请先确认记录来源。':'';
    dialog('结构生成后复查',`<section id="room-follow">
      <div class="room-actions">
        <strong>${escape(pair.info.label)} · ${pair.info.width} × ${pair.info.height}</strong>
        <button class="btn" data-rf-back>返回生成对照</button>
      </div>
      <p class="help">${caption(pair.before.captured_ms)}　→　${caption(pair.info.captured_ms)}　→　${caption(report.latest.captured_ms)}</p>
      <div class="rf-summary">
        <div><b>新增图层</b><p>${tagged(d.retained,'仍在')}　${d.emptied} 清空　${d.replaced} 变化</p></div>
        <div><b>新增对象</b><p>${tagged(d.present,'仍在')}　${d.absent} 未见　${d.repeated} 重复</p></div>
        <div><b>其他变化</b><p>${tagged(kept,'项原有内容')}　${nearby} 项附近内容</p></div>
      </div>
      <div class="room-actions rf-filters">
        <select id="rf-state" aria-label="复查结果">${scopes.map(([k,n])=>`<option value="${k}">${n} · ${countOf(k)}</option>`).join('')}</select>
        <select id="rf-type" aria-label="复查对象"><option value="all">图层和对象</option><option value="layer">仅图层</option><option value="object">仅对象</option></select>
        <input id="rf-search" type="search" placeholder="搜索材质、对象或坐标" aria-label="搜索材质、对象或坐标">
        <span id="rf-count" role="status"></span>
        <button class="btn" id="rf-prev">上页</button><button class="btn" id="rf-next">下页</button>
      </div>
      <div class="rf-table"><table><thead><tr><th>坐标</th><th>图层或对象</th><th>生成前</th><th>生成时</th><th>复查时</th><th>结果</th></tr></thead><tbody></tbody></table></div>
      <div class="rf-note">远处变化 ${d.distant_cells} 格，其他对象减少 ${d.distant_missing} 个、增加 ${d.distant_extra} 个。<b>${caution}</b><br>
      对象按同名同格计数。“仍在”也可能是重新生成，无法确认实例身份、结构归属或同一世界。</div>
    </section>`);
    const host=document.getElementById('room-follow'),el=k=>host.querySelector('#rf-'+k);
    host.querySelector('[data-rf-back]').onclick=()=>showPair(pair,null,-1);
    let offset=0,visible=[];
    function page(){
      const rows=visible.slice(offset,offset+limit);
      const body=host.querySelector('tbody');
      body.innerHTML=rows.map(o=>`<tr data-rf-kind="${o.scope}"><td>${o.x}, ${o.y}</td>
        <td>${escape(o.title)}</td>${o.vals.map(v=>`<td>${escape(v)}</td>`).join('')}<td>${o.description}</td></tr>`).join('')||
        `<tr><td colspan="6" class="rf-empty">${items.length?'当前筛选下没有记录。':'这次对照没有新增内容，原有与附近内容也未发现变化。'}</td></tr>`;
      el('prev').disabled=offset===0;el('next').disabled=offset+limit>=visible.length;
      el('count').textContent=(visible.length?(offset+1)+'–'+(offset+rows.length)+' / ':'')+visible.length+' 项';
      host.querySelector('.rf-table').scrollTop=0;
    }
    function filter(){
      offset=0;
      const text=el('search').value.trim().toLowerCase().replaceAll('，',',').replace(/,\s*/g,',');
      const type=el('type').value,scope=el('state').value;
      visible=items.filter(o=>matches(o,scope)&&(type==='all'||type===o.type)&&
        (!text||[o.title,o.description,o.x+','+o.y,...o.vals].some(v=>v.toLowerCase().includes(text))));
      page();
    }
    if(!countOf('issues'))el('state').value='all';
    el('search').oninput=el('state').onchange=el('type').onchange=filter;
    el('prev').onclick=()=>{offset=Math.max(0,offset-limit);page();};
    el('next').onclick=()=>{if(offset+limit<visible.length)offset+=limit;page();};
    filter();
  }
  window.CTWRoomFollowUp=(context,host,pair,document)=>{
    const choose=host.querySelector('[data-rf-choose]'),input=host.querySelector('[data-rf-file]'),
      note=host.querySelector('[data-room-pair-note]');
    if(!choose||!document||!pair.archived)return;
    choose.onclick=()=>input.click();
    input.onchange=async()=>{
      const file=input.files?.[0];input.value='';
      if(!file||choose.disabled||!host.isConnected)return;
      choose.disabled=true;
      note.textContent='正在核对生成前、生成时和复查时的三份记录…';
      try{
        if(file.size>24*1024*1024)throw Error('第三次全图记录超过 24 MB');
        const latest=await file.text();
        if(!host.isConnected)return;
        const result=await context.invoke('review_room_follow_up',{document,latest});
        if(!host.isConnected)return;
        if(!result?.ok)throw Error(result?.error||'复查失败');
        const rows=details(pair,JSON.parse(document),JSON.parse(latest),result,context.objectLabel);
        render(context,pair,result,rows);
      }catch(e){if(host.isConnected)note.textContent=String(e?.message||e);}
      finally{choose.disabled=false;}
    };
  };
})();
