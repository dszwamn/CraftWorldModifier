// Selection is a way to find candidates. Every deletion gets a one-object,
// one-cell review keyed to its registered anchor, including large sprites.
window.CTWMapItems=function({read,hits,selection,active,current,sameWorld,writeReady,
  busy,bind,scanRows,validSerial,invoke,dialog,escape,toast,refresh}) {
  const name=o=>({home:'主门（主仓库）',portal:'世界传送门（关卡门）',primal_portal:'原始关卡传送门'}[o.id]||o.name||o.id);
  const identity=o=>o.id+'@'+o.col+','+o.row;
  const isGate=o=>o.id==='portal'||o.id==='primal_portal';
  const needsAck=o=>isGate(o)||o.map_single===true;
  const number=o=>validSerial(o.serial)?' · #'+o.serial:'';
  const label=o=>escape(name(o))+' <span class="mono">'+escape(number(o))+'</span>';
  const canRemove=o=>o.registered===true&&validSerial(o.serial)&&o.item_id===o.id&&
    o.map_removable===true&&!/^0x0+$/i.test(o.address)&&o.id!=='home';
  const pick=o=>({address:o.address,serial:o.serial,id:o.id,col:o.col,row:o.row});
  const same=(a,b)=>!!b&&b.id===a.id&&a.col===b.col&&a.row===b.row;
  const areaOf=o=>selection.rect(o,o);
  const selected=()=>{
    const {map,area}=read();
    if(!active()||!current()||!map||!area||!selection.size(area))return null;
    const visible=hits(area);
    return {map,area,visible,one:selection.size(area)===1};
  };
  function paint(){
    const btn=document.querySelector('[data-map-items]');
    if(!btn)return;
    const s=selected();
    btn.hidden=!s;
    if(!s)return;
    const group=s.visible,n=group.length;
    const detail=n===1?name(group[0]):n?n+' 个物件':s.one?'本格物件':'选区物件';
    const intent=writeReady()?'查看与删除':'查看物件';
    const k=btn.querySelector('strong'),op=btn.querySelector('span');
    if(k.textContent!==detail)k.textContent=detail;
    if(op.textContent!==intent)op.textContent=intent;
    btn.disabled=busy();
    btn.title='单独核对物件，保留前景和内层方块';
    btn.dataset.found=String(!!n);
  }
  async function open(){
    const source=selected();if(!source||busy())return;
    const {map,area,visible,one}=source;
    const tags=new Set(visible.map(identity)),selectionKey=selection.key(area);
    const validWorld=()=>active()&&current()&&sameWorld(read().map,map)&&
      selection.key(read().area)===selectionKey;
    const inScope=o=>selection.contains(area,o)||(one&&tags.has(identity(o)));
    dialog('地图物件','<div class="mo-scope" role="status">正在读取本局物件…</div>');
    const host=document.querySelector('.mo-scope');
    if(!host)return;
    let rows=[],focus=null,plan=null,waiting=false,revision=0;
    const connected=()=>host.isConnected&&validWorld();
    const stale='地图、选区或物件已变化，请重新选取。';
    const back='<button class="btn" data-action="close-dialog">返回地图</button>';
    const closeRow=()=>'<div class="mo-actions">'+back+'</div>';
    const warn=(note,ok=false)=>{
      focus=plan=null;
      host.innerHTML='<p class="mo-note'+(ok?' good':'')+'">'+escape(note)+'</p>'+closeRow();
    };
    function list(){
      focus=plan=null;
      const editable=writeReady()&&!busy();
      const loc=one?'选格 ('+area.left+', '+area.top+')':selection.size(area)+' 格选区';
      let html='<div class="mo-caption"><b>'+loc+' · '+rows.length+' 件</b><span>'+
        (one?'按物件编号选择':'按实际选中的锚点列出')+'</span></div>';
      if(!rows.length)html+='<p class="mo-note">这里没有读到独立物件。可以放大后点选物件底部，或在「方块」中检查前景和内层。</p>';
      else if(!editable)html+='<p class="mo-note">当前只读。要删除物件，请先在地图顶部打开「允许编辑」。</p>';
      html+='<div class="mo-list">'+rows.map((o,i)=>{
        const enabled=canRemove(o)&&editable;
        const reason=canRemove(o)?'':o.map_remove_reason||'本局无法核实该物件的独立移除条件。';
        return '<div class="mo-row"><div><strong>'+label(o)+'</strong>'+
          '<small>锚点 ('+o.col+', '+o.row+') · '+escape(o.id)+'</small>'+
          (reason?'<small class="mo-reason">'+escape(reason)+'</small>':'')+'</div>'+
          (enabled?'<button class="btn small" type="button" data-mo-review="'+i+'">核对删除</button>':'<span class="tag">仅查看</span>')+'</div>';
      }).join('')+'</div>';
      host.innerHTML=html+closeRow();
    }
    const matchesPlan=(v,o)=>v?.ok===true&&v.read_only===true&&v.executed===false&&
      v.can_apply===true&&sameWorld(v,map)&&typeof v.key==='string'&&!!v.key&&
      v.action?.kind==='remove'&&Array.isArray(v.source)&&v.source.length===1&&same(o,v.source[0])&&
      Array.isArray(v.source_serials)&&v.source_serials.length===1&&v.source_serials[0]===o.serial&&
      Object.entries(areaOf(o)).every(([n,x])=>v.area?.[n]===x)&&
      Array.isArray(v.copies)&&v.copies.length===0&&Number.isInteger(v.before)&&v.before>0&&v.after===v.before-1;
    async function preview(o){
      if(waiting||!connected()||!writeReady()||busy()||!canRemove(o)||!inScope(o))return;
      const token=++revision;
      waiting=true;focus=plan=null;
      host.textContent='正在核对物件编号和位置…';
      try{
        const v=await invoke('preview_object_selection',{pid:map.pid,signature:map.signature,
          world_session:map.world_session,area:areaOf(o),selected:[pick(o)],action:{kind:'remove'}});
        if(!host.isConnected||revision!==token)return;
        if(!connected()||!writeReady()||!matchesPlan(v,o))return warn(v?.error||stale);
        plan=v;focus=o;
        const gate=isGate(o),ack=needsAck(o);
        const neighbours=rows.filter(r=>r!==o&&r.col===o.col&&r.row===o.row).length;
        const risk=(gate&&o.onlyGate?'本局只读到这一座关卡传送门。':'')+
          (o.map_warning||(ack?'该物件与游戏进度相关，请确认后操作。':''));
        host.innerHTML='<div class="mo-target"><strong>'+label(o)+'</strong><small>'+escape(o.id)+
          ' · 锚点 ('+o.col+', '+o.row+')</small></div>'+
          '<p>只删除这一个物件，保留前景、内层和周围方块。'+(neighbours?'同格另有 '+neighbours+' 件物件会保留。':'')+'</p>'+
          '<p class="mo-note">'+escape(risk)+'此操作无法撤销。</p>'+
          (ack?'<label class="mo-ack"><input type="checkbox" data-mo-ack>我已了解'+(gate?'对通关进度':'对关联英雄')+'的影响</label>':'')+
          '<div class="mo-actions">'+(rows.length>1?'<button class="textbtn" data-mo-back>重新选择</button>':'')+
          '<button class="btn" data-action="close-dialog">取消</button>'+
          '<button class="btn danger-outline" data-mo-delete '+(ack?'disabled':'')+'>确认删除 #'+o.serial+'</button></div>';
      }catch(e){if(host.isConnected&&revision===token)warn(String(e.message||e))}
      finally{if(token===revision)waiting=false}
    }
    async function confirm(){
      const o=focus,v=plan;
      if(waiting||!o||!v||!matchesPlan(v,o))return;
      if(needsAck(o)&&!host.querySelector('[data-mo-ack]')?.checked)return;
      if(!connected()||!writeReady()||busy())return warn(stale);
      waiting=true;focus=plan=null;
      let submitted=false,ok=false,result=stale;
      host.textContent='正在复核原物件和同格保留项…';
      try{
        const check=await invoke('recheck_object_selection',{key:v.key,export:false});
        if(!host.isConnected)return;
        if(!connected()||!writeReady()||busy()||check?.key!==v.key||!matchesPlan(check,o)||check.same_instances!==true)
          {result=check?.error||stale;return;}
        bind(true);
        submitted=true;host.textContent='已提交，正在核对游戏里的物件…';
        const r=await invoke('apply_object_selection',{key:v.key,action:{kind:'remove'},count:1,confirmed_serial:o.serial});
        ok=r?.ok===true&&current()&&sameWorld(read().map,map)&&sameWorld(r,map)&&r.key===v.key&&r.action?.kind==='remove'&&
          r.requested===1&&r.verified===1&&r.attempted===1&&Array.isArray(r.objects)&&r.objects.length===1&&
          r.objects[0].serial===o.serial&&same(o,r.objects[0]);
        result=ok?'已确认删除 '+name(o)+number(o)+'，保留了同格方块。':
          ((r?.error||'没有确认物件已移除。')+' 请先刷新地图核对，勿重复提交。');
      }catch(e){result=String(e.message||e)+(submitted?' 请先刷新地图核对，勿重复提交。':'')}
      finally{
        waiting=false;
        if(submitted){
          try{await refresh(map)}catch(e){result+=' 请手动刷新地图。'}
          finally{bind(false)}
        }
        if(host.isConnected)warn(result,ok);
        else if(submitted)toast(result);
      }
    }
    host.onchange=e=>{
      if(e.target.matches('[data-mo-ack]'))host.querySelector('[data-mo-delete]').disabled=!e.target.checked;
    };
    host.onclick=e=>{
      if(waiting)return;
      const btn=e.target.closest('button');
      if(!btn||btn.disabled)return;
      if(btn.hasAttribute('data-mo-back'))list();
      else if(btn.dataset.moReview!=null){const o=rows[Number(btn.dataset.moReview)];if(o)preview(o)}
      else if(btn.hasAttribute('data-mo-delete')&&e.detail<=1)confirm();
    };
    try{
      const raw=await invoke('scan_map_world_objects',{precise:false});
      if(!host.isConnected)return;
      if(!connected())return warn(stale);
      if(raw?.build!==27594712||raw.unreadable_objects!==0||raw.read_only!==true)
        return warn(raw?.error||'无法完整读取本局物件，请刷新地图再试。');
      const all=scanRows(raw,map,map.pid);
      const gates=all.filter(isGate).length;
      rows=all.filter(inScope).map(o=>({...o,onlyGate:gates===1}));
      list();
      if(rows.length===1&&tags.has(identity(rows[0]))&&canRemove(rows[0])&&writeReady())await preview(rows[0]);
    }catch(e){if(host.isConnected)warn(String(e.message||e))}
  }
  return {open,paint};
};
