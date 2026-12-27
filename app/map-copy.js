// A self-contained editor for a disk map. The rendered map is immutable.
// Only a revalidated sequence of strokes can be exported by the Rust host.
(() => {
  'use strict';
  const FORMAT='ctw-map-copy/1', EMPTY=65535;
  const hash=s=>typeof s==='string' && /^[0-9a-f]{64}$/i.test(s);
  const coords=['left','top','right','bottom'];
  const hasKeys=(v,keys)=>v && typeof v==='object' && !Array.isArray(v) &&
    Object.keys(v).length===keys.length && keys.every(k=>Object.hasOwn(v,k));
  const clamp=(n,a,b)=>Math.max(a,Math.min(b,n));

  // The generic overlay shortcuts must not silently discard an unsaved draft.
  window.addEventListener('keydown',e=>{
    const host=document.getElementById('map-copy');
    if (!host || host.inert || !(e.key==='Escape' || (e.ctrlKey && e.key.toLowerCase()==='k'))) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (e.key==='Escape') {
      const cancel=host.querySelector('#mc-cancel');
      if (!cancel.hidden) cancel.click();
      else host.closest('.dialog').querySelector('[data-action="close-dialog"]').click();
    }
  },true);

  window.CTWMapCopy=({map,index,material,layer,invoke,dialog,blockColor,integer,escape,isCurrent,outline=null})=>{
    const {width:w,height:h,tiles,profile,slot,file,size,modified_ms,sha256}=map;
    const source={profile,slot,file,size,modified_ms,sha256};
    const names=new Map(map.materials.map(m=>[m.id,m.title || m.name]));
    const known=id=>id===EMPTY || names.has(id);
    const waterCodes=[0,128,129,131,135,143,159];
    const env=map.environment;
    const hasTerrain=!!env && Array.isArray(env.water) && env.water.length===tiles.length &&
      Array.isArray(env.explored) && env.explored.length===tiles.length &&
      env.water.every(v=>waterCodes.includes(v)) && env.explored.every(v=>v===0||v===1);
    const layers={front:'前景',inner:'内层',...(hasTerrain?{water:'水位',explored:'探索'}:{})};
    const terrainLayer=k=>k==='water' || k==='explored';
    const validValue=(k,v)=>k==='water'?waterCodes.includes(v):k==='explored'?(v===0||v===1):known(v);
    const label=id=>id===EMPTY?'空白':names.get(id)+' #'+id;
    const describe=(k,v)=>k==='water'?(v===0?'水位 0（无标记）':v===128?'水位 0（有标记）':'水位 '+(v&31)):
      k==='explored'?(v?'已探索':'未探索'):label(v);
    const options=map.materials.slice().sort((a,b)=>b.front+b.inner-a.front-a.inner || a.id-b.id)
      .map(m=>`<option value="${m.id}">${escape(label(m.id))}</option>`).join('');
    const tab=(id,text,active=false)=>`<button id="mc-${id}" class="${active?'active':''}" aria-pressed="${active}">${text}</button>`;
    dialog('编辑地图副本',`<div id="map-copy">
      <div class="mc-map">
        <div class="mc-toolbar">
          <div class="segmented">${tab('pan','平移',true)}${tab('pick','框选')}</div>
          <button id="mc-all" class="btn">选择全图</button>
          <div class="mc-zoom">
            <button class="btn" id="mc-out" aria-label="缩小">−</button>
            <button class="btn" id="mc-fit" title="完整显示地图">100%</button>
            <button class="btn" id="mc-in" aria-label="放大">＋</button>
          </div>
          <select id="mc-locations" hidden aria-label="查看模板对象位置"></select>
          <button class="btn soft" id="mc-transfer" title="将可导出的地图清单留在本工具中，供同一世界的整合副本使用" hidden>暂存到整合</button>
          <div class="segmented">${tab('original','原图')}${tab('copy','副本',true)}</div>
        </div>
        <div class="mc-screen"><canvas id="mc-canvas" tabindex="0" aria-label="地图副本，滚轮缩放，框选模式下单击选择一格或拖动选择区域"></canvas>
          <div class="mc-caption">${escape(file)}　${w} × ${h}　<span id="mc-display"></span></div>
        </div>
        <div id="mc-point">滚轮缩放 · 切换到框选后，单击选一格，拖动选择区域</div>
      </div>
      <aside class="mc-panel" id="mc-editor">
        <div class="mc-row"><strong>选区</strong><span id="mc-range"></span></div>
        <div class="mc-coords">${coords.map((k,i)=>`<label>${['起点 X','起点 Y','终点 X','终点 Y'][i]}<input id="mc-${k}" type="number" step="1" min="0" max="${(i%2?h:w)-1}" placeholder="—"></label>`).join('')}</div>
        <label>编辑图层<select id="mc-layer">${Object.entries(layers).map(([k,n])=>`<option value="${k}">${n}</option>`).join('')}</select></label>
        <label>仅替换<select id="mc-filter"></select></label>
        <label>替换为<select id="mc-target"></select></label>
        <div class="mc-brush"><label title="仅本次前景或内层操作跳过全部图内固定锚点。不推定对象的其他占地。"><input id="mc-skip" type="checkbox">避开固定对象格</label>
          <button id="mc-add" class="btn primary" disabled>加入预览</button></div>
        <div class="mc-row"><strong id="mc-steps">操作记录</strong>
          <div><button id="mc-undo" class="btn" disabled>撤销</button> <button id="mc-redo" class="btn" disabled>重做</button></div>
        </div>
        <div id="mc-history"></div>
        <div id="mc-totals"></div>
      </aside>
      <div class="mc-footer">
        <div id="mc-status" role="status" aria-live="polite"></div>
        <input id="mc-file" type="file" accept=".json,application/json" hidden>
        <input id="mc-check-file" type="file" accept=".sav" hidden>
        <input id="mc-room-file" type="file" accept=".json,application/json" hidden>
        <button id="mc-template" class="btn" title="从内嵌目录选择模板，只填副本的空白层">放置模板…</button>
        <button id="mc-room" class="btn" title="选择 room-pair 对照文件，按层预览新增位置">生成对照…</button>
        <button id="mc-front" class="btn" hidden>仅前景</button>
        <button id="mc-inner" class="btn" hidden>仅内层</button>
        <button id="mc-both" class="btn soft" hidden>两层</button>
        <button id="mc-import" class="btn">导入草稿</button>
        <button id="mc-check" class="btn" title="将独立文件与当前预览的内容摘要比较" disabled>核对副本</button>
        <button id="mc-draft" class="btn" disabled>保存草稿</button>
        <button id="mc-save" class="btn soft" disabled>导出副本…</button>
        <label class="copy-keep" hidden title="同时保留这一份世界原档，自动保存后仍可复核。不会备份整个槽位。"><input id="mc-keep" type="checkbox">保留原档</label>
        <button id="mc-layout" class="btn soft" hidden>保存对象布局</button>
        <button id="mc-cancel" class="btn" hidden>取消</button>
        <button id="mc-confirm" class="btn primary" hidden>确认导出</button>
      </div>
    </div>`);
    const host=document.getElementById('map-copy');
    const el=k=>host.querySelector('#mc-'+k);
    const canvas=el('canvas'), ctx=canvas.getContext('2d');
    const alive=()=>host.isConnected && isCurrent();
    let steps=[], future=[], review=null, showOriginal=false;
    let observation=null,roomBatch=null,placements=[],pending=null,back=null;
    let picker=null;
    let tool='pan', area=null, drag=null, busy=false, confirming=false, savedRevision=null;
    let zoom=1, dx=0, dy=0, base=null, grid=null, frame=0;
    const note=(s,state='')=>{
      el('status').textContent=s;
      el('status').title=s;
      el('status').dataset.state=state;
    };
    const bound=()=>review?.project.retained_unused_ids?.length||0;
    const caveat=()=>`保留 ${bound()} 种用量归零的材质，需原档复核。游戏加载未验证。`;
    const hasRoom=()=>roomBatch && steps.length>=roomBatch.count;
    const activeFills=(length=steps.length)=>placements.filter(g=>g.start+g.count<=length);
    const spans=groups=>groups.map(({start,count})=>({start,count}));
    const sources=groups=>groups.filter(g=>g.origin).map(g=>g.origin);
    const sourceKeys=['start','file','template_sha256','left','top','scope','variant'];
    const sameSource=(a,b)=>a===b||!!(hasKeys(a,sourceKeys)&&hasKeys(b,sourceKeys)&&sourceKeys.every(k=>a[k]===b[k]));
    const sameFills=(a,b)=>a.length===b.length&&a.every((g,i)=>
      g.start===b[i].start&&g.count===b[i].count&&sameSource(g.origin,b[i].origin));
    const actions=(n,k,fills=activeFills())=>n-k+Number(k>0)-fills.reduce((t,g)=>t+g.count-1,0);
    const groupSize=()=>hasRoom()?roomBatch.count:0;
    const countLabel=()=>`${actions(steps.length,groupSize())} 步`+
      (groupSize()?`，含 ${groupSize()} 个清空区段`:'')+
      (activeFills().length?`，含 ${activeFills().length} 组放置`:'');
    const originFor=k=>k&&roomBatch?.outline?roomBatch.origin:null;
    const grouped=(k,fills=activeFills(),origin=originFor(k))=>({
      ...k?{clear_segments:k}:{},...fills.length?{fill_groups:spans(fills)}:{},...origin?{room_source:origin}:{},
      ...fills.some(g=>g.origin)?{placement_sources:sources(fills)}:{}
    });
    const roomNotice=()=>!hasRoom()?'':roomBatch.outline?
      '匹配轮廓清空 '+roomBatch.layers+' 层，保留重叠 '+roomBatch.overlap+' 层、对象格 '+roomBatch.occupied+' 层。未确认结构归属。':roomBatch.imported?
      `已合并 ${roomBatch.count} 个清空区段，可整体撤销。草稿不含结构归属证据。`:`对照仅回退新增的 ${roomBatch.layers} 层，保留 ${roomBatch.anchors_kept} 个关联锚点。结构归属未确认。`;
    const secondaryNotice=()=>map.version===2?'第二世界导出为独立副本，可在同一原档合并清单。游戏加载尚未验证。':'';
    const guarded=s=>hasKeys(s.filter,['skip_fixed']);
    const valueOfFilter=s=>guarded(s)?s.filter.skip_fixed:s.filter?.only;
    const restoreFilter=s=>{el('filter').value=String(valueOfFilter(s)??'any');el('skip').checked=!!guarded(s);};
    function objectNotice(){
      if(!review?.project.candidate_sha256)return '';
      const o=review.objects;
      if(!o?.verified)return '独立对象表未确认。';
      return '已保留 '+o.records+' 条对象、'+o.rooms+' 条登记。'+(o.touched_cells?
        '材质变化涉及 '+o.touched_cells+' 格中的 '+o.touched_anchors+' 个固定锚点。':'全部 '+o.fixed.length+' 个固定对象格的材质未变。');
    }
    const notice=()=>secondaryNotice()+roomNotice()+objectNotice()+(activeFills().length?'已加入 '+activeFills().length+' 组放置，已避开固定对象所在格，不生成独立对象。':'')+(review?.project.blocked || (bound()?caveat():map.version===2?'原存档保持不变。':
      hasRoom()?'仅改副本，不处理独立对象。':'只导出地图文件和草稿。原存档保持不变，独立对象不随方块移动。'));
    const activeLayer=()=>picker?.active()?back.side:el('layer').value;
    function layerOptions(){
      const k=activeLayer(),extra=terrainLayer(k);
      const values=extra?(k==='water'?waterCodes:[0,1]).map(v=>`<option value="${v}">${describe(k,v)}</option>`).join(''):options;
      const prev=el('filter').value;
      el('filter').innerHTML=`<option value="any">${extra?'所有状态':'所有材质（含空白）'}</option>`+
        (extra?'':'<option value="65535">仅空白</option>')+values;
      el('target').innerHTML=`<option value="">选择目标${extra?layers[k]:'材质'}</option>`+
        (extra?'':'<option value="65535">清空此层</option>')+values;
      if (!extra && el('layer').lastType==='tile' && prev) el('filter').value=prev;
      el('layer').lastType=extra?'terrain':'tile';
    }
    const validRange=r=>r && coords.every((k,i)=>Number.isInteger(r[k]) && r[k]>=0 && r[k]<(i%2?h:w)) &&
      r.left<=r.right && r.top<=r.bottom;
    const readRange=()=>Object.fromEntries(coords.map(k=>[k,el(k).valueAsNumber]));
    const areaSize=r=>(r.right-r.left+1)*(r.bottom-r.top+1);
    function clearCount(doc){
      if(!doc||!Object.hasOwn(doc,'clear_segments'))return 0;
      const n=doc.clear_segments;
      if(!Number.isSafeInteger(n)||n<1||n>8192||!Array.isArray(doc.steps)||n>doc.steps.length)
        throw Error('清空区段数量无效，一组最多 8192 个。');
      return n;
    }
    function roomOrigin(doc,group){
      if(!doc||!Object.hasOwn(doc,'room_source'))return null;
      const ref=doc.room_source;
      if(!group||!hasKeys(ref,['template_key','scope'])||!hash(ref.template_key)||
          !['front','inner','both'].includes(ref.scope))throw Error('草稿房间来源无效。');
      return ref;
    }
    // A room label is reconstructed by Rust from the source map and the
    // local template. Never display a user-supplied label from a JSON draft.
    function reviewedRoom(result,group,origin){
      const ref=roomOrigin(result.project,group),verified=result.verified_room;
      if(!origin&&!ref&&!Object.hasOwn(result,'verified_room'))return null;
      const s=verified?.selection,a=s?.area;
      if(!origin||!ref||ref.template_key!==origin.template_key||ref.scope!==origin.scope||
        typeof verified?.label!=='string'||!verified.label||verified.label.length>512||
        !validRange(a)||s.scope!==origin.scope||!Number.isSafeInteger(s.registration)||s.registration<0||s.registration>=512||
        !Number.isSafeInteger(s.anchors_kept)||s.anchors_kept<=0||s.anchors_kept>20000||
        ![s.front,s.inner,s.overlap,s.occupied,s.unselected].every(v=>Number.isSafeInteger(v)&&v>=0)||
        s.front+s.inner+s.overlap+s.occupied+s.unselected>2*areaSize(a)||
        (s.scope==='both'?s.unselected:s.scope==='front'?s.inner:s.front))
        throw Error('房间来源、登记或图层数量与重算结果不符。');
      let front=0,inner=0;
      for(const step of result.project.steps.slice(0,group)){
        if(step.left<a.left||step.right>a.right||step.top<a.top||step.bottom>a.bottom)
          throw Error('清空区段越过原房间。');
        if(step.layer==='front')front+=areaSize(step);else inner+=areaSize(step);
      }
      if(front!==s.front||inner!==s.inner)throw Error('清空区段和原房间图层不符。');
      return {outline:true,origin,label:verified.label,overlap:s.overlap,occupied:s.occupied,
        count:group,layers:front+inner,area:a};
    }
    function fillGroups(doc,clear=0){
      if(!doc||!Object.hasOwn(doc,'fill_groups')&&!Object.hasOwn(doc,'placement_sources'))return [];
      const list=doc.fill_groups;
      if(!Array.isArray(list)||!list.length||list.length>128||!Array.isArray(doc.steps))
        throw Error('放置分组记录无效。');
      let total=clear,end=clear;
      const groups=list.map(g=>{
        if(!hasKeys(g,['start','count'])||!Number.isSafeInteger(g.start)||!Number.isSafeInteger(g.count)||
          g.start<end||g.count<1||(total+=g.count)>8192||(end=g.start+g.count)>doc.steps.length)
          throw Error('放置区段为空、重叠或超出范围。');
        return {start:g.start,count:g.count};
      });
      if(!Object.hasOwn(doc,'placement_sources'))return groups;
      const refs=doc.placement_sources;
      if(!Array.isArray(refs)||!refs.length||refs.length>groups.length)throw Error('模板来源数量无效。');
      let last=-1;
      for(const ref of refs){
        const group=groups.find(g=>g.start===ref?.start);
        if(!group||ref.start<=last||!hasKeys(ref,sourceKeys)||!hash(ref.template_sha256)||
          typeof ref.file!=='string'||!ref.file.endsWith('.map')||ref.file.length>255||/[\\/:]/.test(ref.file)||
          !Number.isSafeInteger(ref.left)||ref.left<0||ref.left>=w||!Number.isSafeInteger(ref.top)||ref.top<0||ref.top>=h||
          !['front','inner','both'].includes(ref.scope)||ref.variant!==null&&(!Number.isSafeInteger(ref.variant)||ref.variant<1||ref.variant>24))
          throw Error('模板来源、组合、分组顺序或落点无效。');
        group.origin=ref;
        last=ref.start;
      }
      return groups;
    }
    function reviewedFills(result,fills,output){
      const n=sources(fills).length,items=result.verified_placements;
      if(n===0&&!Object.hasOwn(result,'verified_placements'))return fills;
      if(!n||!Array.isArray(items)||items.length!==n)throw Error('模板来源复核数量不符。');
      let index=0;
      return fills.map(({start,count,origin})=>{
        if(!origin)return {start,count};
        const v=items[index++],a=v?.area;
        if(!sameSource(origin,v?.source)||typeof v.name!=='string'||!v.name||v.name.length>512||!validRange(a)||
          a.left!==origin.left||a.top!==origin.top||!Number.isSafeInteger(v.unchanged)||v.unchanged<0)
          throw Error('模板来源与本机重算的名称、组合或落点不符。');
        let front=0,inner=0,matching=0;
        for(const s of result.project.steps.slice(start,start+count)){
          if((origin.scope!=='both'&&s.layer!==origin.scope)||s.left<a.left||s.top<a.top||s.right>a.right||s.bottom>a.bottom)
            throw Error('放置区段超出模板图层或落点范围。');
          const side=Number(s.layer==='inner');
          if(side)inner+=areaSize(s);else front+=areaSize(s);
          for(let y=s.top;y<=s.bottom;y++)for(let x=s.left;x<=s.right;x++)
            matching+=Number(output[y*w+x][side]===s.target);
        }
        if(front!==v.added_front||inner!==v.added_inner||front+inner+v.unchanged>areaSize(a)*(origin.scope==='both'?2:1))
          throw Error('放置区段与本机重算的新增图层数不符。');
        const name='放置 · '+v.name+(origin.variant?' #'+origin.variant:'');
        return {start,count,origin,name,area:a,matching,front,inner,unchanged:v.unchanged};
      });
    }
    function readSteps(raw,group=0,fills=[]) {
      if (!Array.isArray(raw) || !raw.length || group>raw.length || actions(raw.length,group,fills)>128) throw Error('草稿需包含 1 至 128 步操作');
      let visits=0;
      const seen=new Set();
      let batch=0;
      return raw.map((s,n)=>{

        if (!hasKeys(s,['layer',...coords,'filter','target']) || !Object.hasOwn(layers,s.layer) ||
          !validRange(s) || !validValue(s.layer,s.target) || (s.filter!=='any' && !(hasKeys(s.filter,['only']) && validValue(s.layer,s.filter.only)) &&
            !(guarded(s)&&!terrainLayer(s.layer)&&(s.filter.skip_fixed===null||validValue(s.layer,s.filter.skip_fixed)))))
          throw Error('图层、选区或材质与此地图不符');
        if ((visits+=areaSize(s))>8000000) throw Error('操作总面积过大，请减少步骤');
        const {layer,left,top,right,bottom,filter,target}=s;
        if(n<group){
          if(!['front','inner'].includes(layer)||target!==EMPTY||filter==='any'||filter.only===EMPTY)
            throw Error('清空区段只允许逐格匹配前景或内层。');
          const side=layer==='front'?0:1;
          for(let y=top;y<=bottom;y++)for(let x=left;x<=right;x++){
            const i=y*w+x, k=i*2+side;
            if(tiles[i][side]!==filter.only||seen.has(k))throw Error('清空区段重叠或原材质不匹配。');
            seen.add(k);
          }
        }
        if(batch<fills.length && n>=fills[batch].start+fills[batch].count)batch++;
        if(batch<fills.length && n>=fills[batch].start &&
            (!['front','inner'].includes(layer)||target===EMPTY||filter?.only!==EMPTY))
          throw Error('放置区段只允许填充空白前景或内层。');
        return {layer,left,top,right,bottom,filter,target};
      });
    }
    // Replay material strokes independently. Validate each group at its
    // own position in history, after any earlier manual edits and erasures.
    function checkMaterialSteps(next,fills,output,perStep,fixed){
      const expected=new Uint16Array(tiles.length*2);
      for(let i=0;i<tiles.length;i++){
        expected[2*i]=tiles[i][0];expected[2*i+1]=tiles[i][1];
      }
      let batch=0;
      next.forEach((s,n)=>{
        if(batch<fills.length&&n>=fills[batch].start+fills[batch].count)batch++;
        if(terrainLayer(s.layer))return;
        const adding=batch<fills.length&&n>=fills[batch].start;
        let changes=0;
        for(let y=s.top;y<=s.bottom;y++)for(let x=s.left;x<=s.right;x++){
          const i=(y*w+x)*2+(s.layer==='inner'?1:0);
          const old=expected[i];
          if(adding&&old!==EMPTY)throw Error('放置区段涉及已有材质。');
          if(guarded(s)&&fixed.has(y*w+x))continue;
          if(old!==s.target&&(valueOfFilter(s)==null||old===valueOfFilter(s))){
            expected[i]=s.target;changes++;
          }
        }
        if(changes!==perStep[n])throw Error('地图草稿的逐步计数与地图不一致。');
      });
      for(let i=0;i<tiles.length;i++)if(expected[2*i]!==output[i][0]||expected[2*i+1]!==output[i][1])
        throw Error('地图预览与逐格重算结果不符。');
    }
    function validate(result,next,group=0,fills=[]) {
      if (!result?.ok) throw Error(result?.error||'无法预览副本');
      const {project:p,changes:c}=result;
      if (!result.read_only || !hash(result.revision) || p?.format!==FORMAT || p.file!==file || p.source_sha256!==sha256 ||
          clearCount(p)!==group || !sameFills(fillGroups(p,group),fills) ||
          JSON.stringify(readSteps(p.steps,group,fills))!==JSON.stringify(next) || !Array.isArray(c?.cells) ||
          c.total!==p.cells || c.cells.length>tiles.length || !Array.isArray(c.terrain) || c.terrain.length>tiles.length || !Array.isArray(c.per_step) ||
          c.per_step.length!==next.length || c.per_step.some((n,i)=>!Number.isInteger(n) || n<0 || n>areaSize(next[i]) || (i<group && n!==areaSize(next[i]))) ||
          !Array.isArray(c.missing_ids) || c.missing_ids.some(id=>!names.has(id)) ||
          (p.blocked===null ? !hash(p.candidate_sha256) || p.candidate_sha256===sha256 || !p.cells || ![1,2].includes(map.version) :
            !p.blocked || typeof p.blocked!=='string' || p.candidate_sha256!==null))
        throw Error('预览与当前地图或操作不一致，请重新读取');
      let last=-1,front=0,inner=0;
      const output=tiles.slice(), changed=new Set();
      const over=c.terrain.length?{water:env?.water.slice(),explored:env?.explored.slice()}:null;
      for (const row of c.cells) {
        if (!Array.isArray(row) || row.length!==3) throw Error('预览缺少图层');
        const [i,a,b]=row;
        if (!Number.isInteger(i) || i<=last || i>=tiles.length || !known(a) || !known(b) ||
           (tiles[i][0]===a && tiles[i][1]===b)) throw Error('预览中有无效的格子');
        last=i;
        front+=Number(tiles[i][0]!==a);
        inner+=Number(tiles[i][1]!==b);
        output[i]=[a,b];changed.add(i);
      }
      if (front!==c.front || inner!==c.inner || front!==p.front || inner!==p.inner)
        throw Error('预览图层计数不一致');
      const unused=new Set(names.keys());
      for(const [a,b] of output){unused.delete(a);unused.delete(b);}
      const missing=JSON.stringify([...unused].sort((a,b)=>a-b));
      if (JSON.stringify(c.missing_ids)!==missing ||
          (unused.size&&!p.blocked ? JSON.stringify(p.retained_unused_ids)!==missing : Object.hasOwn(p,'retained_unused_ids')))
        throw Error('副本保留的材质与图层用量不一致，请重新核对');
      let water=0,explored=0;
      last=-1;
      for (const row of c.terrain) {
        if (!Array.isArray(row)||row.length!==3 || !hasTerrain) throw Error('水位或探索预览不完整');
        const [i,v,e]=row;
        if (!Number.isInteger(i)||i<=last||i>=tiles.length||!waterCodes.includes(v)||!(e===0||e===1)||
            (env.water[i]===v && env.explored[i]===e)) throw Error('水位或探索预览无效');
        last=i;
        water+=Number(env.water[i]!==v); explored+=Number(env.explored[i]!==e);
        over.water[i]=v;over.explored[i]=e;changed.add(i);
      }
      if (water!==c.water||water!==p.water||explored!==c.explored||explored!==p.explored||changed.size!==p.cells)
        throw Error('预览的净变化计数不一致');
      // Initial room previews are checked against the independent layer
      // diagram below. Recheck each stroke on every undo, redo and import.
      const fixed=new Map(),o=result.objects;
      if(o){
        const valid=n=>Number.isSafeInteger(n)&&n>=0;
        if(!Array.isArray(o.fixed)||![o.records,o.rooms,o.moving,o.off_map].every(valid)||p.candidate_sha256&&o.verified!==true)
          throw Error('独立对象回读不完整。');
        let records=o.moving+o.off_map,prior=-1;
        for(const pair of o.fixed){
          if(!Array.isArray(pair)||pair.length!==2||!valid(pair[0])||pair[0]<=prior||pair[0]>=tiles.length||!valid(pair[1])||!pair[1])
            throw Error('固定对象格重复或位置错误。');
          prior=pair[0];records+=pair[1];fixed.set(prior,pair[1]);
        }
        const hits=c.cells.filter(([i])=>fixed.has(i));
        if(records!==o.records||hits.length!==o.touched_cells||hits.reduce((n,[i])=>n+fixed.get(i),0)!==o.touched_anchors)
          throw Error('独立对象或涉及格数不一致。');
      }else if(next.some(guarded))throw Error('无法取得同一存档中的固定对象格。');
      if(fills.length||next.some(guarded)||group&&!result.evidence&&!result.outline)checkMaterialSteps(next,fills,output,c.per_step,fixed);
      return {tiles:output,environment:over||env,fixed,placements:reviewedFills(result,fills,output)};
    }
    function view() {
      const box=canvas.getBoundingClientRect(), cw=box.width, ch=box.height;
      const scale=Math.min(cw/w,ch/h)*zoom;
      // Leave space for the caption even when the staged template touches
      // the first row. Ordinary pan/zoom keeps the original bounds.
      const mx=Math.max(0,(w*scale-cw)/2), my=Math.max(0,(h*scale-ch)/2)+(pending?48:0);
      dx=clamp(dx,-mx,mx);
      dy=clamp(dy,-my,my);
      return {cw,ch,scale,x:(cw-w*scale)/2+dx,y:(ch-h*scale)/2+dy};
    }
    function render() {
      frame=0;
      if (!alive()) return;
      const {cw,ch,scale,x,y}=view(), dpr=window.devicePixelRatio || 1;
      if (!cw || !ch) return;
      canvas.width=Math.round(cw*dpr);
      canvas.height=Math.round(ch*dpr);
      ctx.scale(dpr,dpr);
      ctx.imageSmoothingEnabled=false;
      const visible=pending?.output||grid, changes=pending?.data.changes||review?.changes;
      if (!base) {
        const data=showOriginal || !visible?tiles:visible.tiles;
        const k=activeLayer(),extra=terrainLayer(k),at=k==='front'?0:1;
        const shown=showOriginal||!visible?env:visible.environment;
        base=document.createElement('canvas');
        base.width=w; base.height=h;
        const g=base.getContext('2d');
        const colors=new Map([...names.keys()].map(id=>[id,blockColor(id)]));
        g.fillStyle='#17232b';
        g.fillRect(0,0,w,h);
        for(let i=0;i<data.length;i++){
          const id=data[i][extra?0:at];
          if (extra) {
            const n=shown[k][i];
            const bg=id===EMPTY?'#17232b':'#34444a';
            g.fillStyle=k==='water'?((n&31)?'hsl(197 72% '+(34+(n&31))+'%)':n===128?'#2d5672':bg):
              (n?(id===EMPTY?'#39746a':'#6ba98d'):bg);
          } else {
            if (id===EMPTY) continue;
            g.fillStyle=colors.get(id);
          }
          g.fillRect(i%w,Math.floor(i/w),1,1);
        }
        if (!showOriginal && changes) {
          g.fillStyle=pending?'#ffcc6144':'#ffcc619e';
          for(const row of extra?changes.terrain:changes.cells) {
            const i=row[0];
            if (extra?env[k][i]!==shown[k][i]:tiles[i][at]!==row[at+1]) g.fillRect(i%w,Math.floor(i/w),1,1);
          }
        }
      }
      ctx.drawImage(base,x,y,w*scale,h*scale);
      if (scale>=13) {
        ctx.lineWidth=1;
        ctx.strokeStyle='#101c2644';
        ctx.beginPath();
        for(let i=1;i<w;i++) {ctx.moveTo(x+i*scale,y);ctx.lineTo(x+i*scale,y+h*scale);}
        for(let i=1;i<h;i++) {ctx.moveTo(x,y+i*scale);ctx.lineTo(x+w*scale,y+i*scale);}
        ctx.stroke();
      }
      const highlight=picker?.active()?pending?.data.placement.area:area;
      if (highlight) {
        const area=highlight;
        const box=[x+area.left*scale,y+area.top*scale,(area.right-area.left+1)*scale,(area.bottom-area.top+1)*scale];
        ctx.strokeStyle='#102439'; ctx.lineWidth=4; ctx.strokeRect(...box);
        ctx.strokeStyle='#8be6ff'; ctx.lineWidth=2; ctx.strokeRect(...box);
        ctx.fillStyle='#8be6ff18'; ctx.fillRect(...box);
      }
      const marks=pending?.data.placement.object_locations;
      const selected=el('locations').value;
      const issue=selectedIssue();
      if(!showOriginal&&issue?.relative){
        const {left,top}=pending.data.placement.area;
        const cx=x+(left+issue.relative[0]+.5)*scale,cy=y+(top+issue.relative[1]+.5)*scale;
        const r=clamp(scale*.32,4,12);
        ctx.save();ctx.beginPath();
        ctx.moveTo(cx-r,cy-r);ctx.lineTo(cx+r,cy+r);ctx.moveTo(cx+r,cy-r);ctx.lineTo(cx-r,cy+r);
        ctx.lineWidth=5;ctx.strokeStyle='#0c161d';ctx.stroke();
        ctx.lineWidth=2.5;ctx.strokeStyle='#ffc16c';ctx.stroke();ctx.restore();
      }
      if(!showOriginal && marks?.length && selected){
        ctx.save();
        for(let i=0;i<marks.length;i++){
          if(selected!=='all'&&selected!==String(i))continue;
          const m=marks[i],cx=x+(m.col+.5)*scale,cy=y+(m.row+.5)*scale;
          if(cx < -12||cx>cw+12||cy < -12||cy>ch+12)continue;
          const r=clamp(scale*.3,3,10);
          ctx.beginPath();
          ctx.moveTo(cx,cy-r);ctx.lineTo(cx+r,cy);ctx.lineTo(cx,cy+r);ctx.lineTo(cx-r,cy);ctx.closePath();
          ctx.lineWidth=3;ctx.strokeStyle='#0c161d';ctx.stroke();
          ctx.fillStyle=m.present?'#ff927f':'#85f5df';ctx.fill();
          if(m.present){
            ctx.beginPath();ctx.arc(cx,cy,Math.max(1,r*.38),0,2*Math.PI);ctx.fillStyle='#0c161d';ctx.fill();
          }
        }
        ctx.restore();
      }
      el('fit').textContent=Math.round(zoom*100)+'%';
      el('out').disabled=zoom<=1;
      el('in').disabled=zoom>=24;
      el('display').textContent=layers[activeLayer()]+' · '+(showOriginal?'原图':pending?'放置预览 · 未加入草稿':review?'副本（金色为变动格）':'副本');
    }
    const repaint=(reset=false)=>{
      if (reset) base=null;
      if (!frame) frame=requestAnimationFrame(render);
    };
    const observer=new ResizeObserver(()=>{
      if (!host.isConnected) return observer.disconnect();
      repaint();
    });
    observer.observe(canvas);
    function point(e,clip=false) {
      const box=canvas.getBoundingClientRect(), v=view();
      let x=Math.floor((e.clientX-box.left-v.x)/v.scale),y=Math.floor((e.clientY-box.top-v.y)/v.scale);
      if (!clip && (x<0 || x>=w || y<0 || y>=h)) return null;
      return {x:clamp(x,0,w-1),y:clamp(y,0,h-1)};
    }
    function inspect(p) {
      if (!p) return;
      const visible=pending?.output||grid;
      const i=p.y*w+p.x, orig=tiles[i], copy=visible?.tiles[i]||orig;
      const part=k=>label(orig[k])+(copy[k]!==orig[k]?' → '+label(copy[k]):'');
      el('point').textContent=`(${p.x}, ${p.y})　前景 ${part(0)}　内层 ${part(1)}`;
      if (hasTerrain) for (const k of ['water','explored']){
        const a=env[k][i],b=visible?.environment[k][i]??a;
        el('point').textContent+='　'+describe(k,a)+(a!==b?' → '+describe(k,b):'');
      }
      const sel=el('locations').value,refs=pending?.data.placement.object_locations;
      if(visible?.fixed?.has(i))el('point').textContent+='　固定锚点 '+visible.fixed.get(i)+' 个';
      if(sel&&!showOriginal&&refs?.length){
        const at=refs.filter((m,i)=>m.col===p.x&&m.row===p.y&&(sel==='all'||sel===String(i)));
        if(at.length)el('point').textContent='模板 · '+at.map(m=>m.name).join('、')+
          (at[0].present?' · 已有 '+at[0].present+' 个固定对象':'')+'　'+el('point').textContent;
      }
      const issue=selectedIssue();
      if(!showOriginal&&issue)el('point').textContent=describeIssue(issue,pending.data.placement.area);
      el('point').title=el('point').textContent;
    }
    function toggle(k,on) {
      el(k).classList.toggle('active',on);
      el(k).setAttribute('aria-pressed',String(on));
    }
    function setView(original) {
      showOriginal=original;
      toggle('original',original);
      toggle('copy',!original);
      el('locations').disabled=original||busy;
      if(pending&&el('locations').value)inspectLocation();
      repaint(true);
    }
    function controls() {
      const placing=!!picker?.active();
      picker?.controls(busy);
      const lock=busy || confirming || !!observation || placing;
      for (const k of [...coords,'layer','filter','target','all','import']) el(k).disabled=lock;
      el('skip').disabled=lock||terrainLayer(activeLayer());
      el('skip').parentElement.hidden=terrainLayer(activeLayer());
      el('add').disabled=lock || !area || !el('target').value || actions(steps.length,groupSize())>=128;
      el('undo').disabled=lock || !steps.length;
      el('redo').disabled=lock || !future.length;
      el('draft').disabled=lock || !review;
      el('check').disabled=lock || !review?.project.candidate_sha256;
      el('save').disabled=lock || !review?.project.candidate_sha256;
      el('transfer').hidden=!review?.project.candidate_sha256||!window.CTWProjectPart||confirming||!!observation||placing;
      el('transfer').disabled=lock;
      el('save').textContent=bound()?'导出等长副本…':'导出副本…';
      el('save').title=bound()?caveat()+' '+review.project.retained_unused_ids.map(label).join('、'):'';
      el('cancel').disabled=el('confirm').disabled=busy;
      el('room').disabled=lock;
      el('template').disabled=lock||actions(steps.length,groupSize())>=128;
      el('pick').textContent=placing?'取点':'框选';
      el('locations').disabled=busy||showOriginal;
      canvas.setAttribute('aria-label',placing?'滚轮缩放，切换到取点后单击选择结构左上角':'地图副本，滚轮缩放，框选模式下单击选择一格或拖动选择区域');
      for(const k of ['draft','save','import','check','room','template']) el(k).hidden=confirming||!!observation||placing;
      for(const k of ['front','inner','both']) {el(k).hidden=!observation;el(k).disabled=busy;}
      el('cancel').hidden=!confirming&&!observation&&!placing;
      el('layout').disabled=busy;
      el('layout').hidden=!placing||!pending?.trial||!pending.data.placement.object_trial?.verified||
        !hash(pending.data.placement.object_trial?.layout_revision);
      el('confirm').hidden=!confirming;
      el('keep').parentElement.hidden=!confirming;
      el('keep').disabled=busy||!confirming;
    }
    function range(r,assign=true) {
      area=validRange(r)?r:null;
      if (assign) for(const k of coords) el(k).value=area?.[k]??'';
      el('range').textContent=area?`${r.right-r.left+1} × ${r.bottom-r.top+1} · ${integer(areaSize(r))} 格`:
        (coords.some(k=>el(k).value)?'请检查起止坐标':'请框选或输入坐标');
      if (area) inspect({x:r.left,y:r.top});
      controls();
      repaint();
    }
    function history() {
      const group=groupSize(),entries=actions(steps.length,group);
      const title=group&&roomBatch.outline?roomNotice():group&&!roomBatch.imported?`其中 ${roomBatch.unchanged} 层原有，${roomBatch.replaced} 层已替换，均保留。`:'';
      el('steps').textContent=entries?'操作记录 · '+entries:'操作记录';
      el('steps').title=group?`${group} 个清空区段可整组撤销，重新导入草稿后仍保留分组。`:'';
      const filled=activeFills();
      let batch=0,pos=group?1:0;
      el('history').innerHTML=(group?`<div title="${group} 个清空区段。${title}"><span>1. ${roomBatch.imported?'清空组 · '+group+' 个区段':(roomBatch.outline?'匹配轮廓 · ':'生成对照 · ')+escape(roomBatch.label)}</span><b>${roomBatch.layers} 层</b></div>`:'')+steps.map((s,i)=>{
        if(i<group)return '';
        if(batch<filled.length&&i>=filled[batch].start+filled[batch].count)batch++;
        if(batch<filled.length&&i>=filled[batch].start){
          const f=filled[batch];
          if(i!==f.start)return '';
          const count=steps.slice(i,i+f.count).reduce((total,st)=>total+areaSize(st),0);
          const name=f.name||('放置组 · '+f.count+' 个区段');
          if(f.origin){
            const a=f.area,scope=layers[f.origin.scope]||'双层';
            const title=`定位 ${name}　${f.origin.file} · ${scope} (${a.left}, ${a.top}) – (${a.right}, ${a.bottom})\n当时新增前景 ${f.front} 层、内层 ${f.inner} 层，原有 ${f.unchanged} 层。当前仍匹配 ${f.matching}/${count} 层。`;
            return `<div><button type="button" data-fill="${f.start}" title="${escape(title)}" aria-label="${escape(title)}">${++pos}. ${escape(name)}</button><b>${f.matching===count?count:f.matching+'/'+count} 层</b></div>`;
          }
          return `<div title="${escape(name)}，${f.count} 个区段"><span>${++pos}. ${escape(name)}</span><b>${count} 层</b></div>`;
        }
        pos++;
        const text=layers[s.layer]+(guarded(s)?' · 避开对象 ':'　')+(valueOfFilter(s)==null?'全部':describe(s.layer,valueOfFilter(s)))+' → '+describe(s.layer,s.target);
        const box=`(${s.left}, ${s.top}) – (${s.right}, ${s.bottom})`;
        return `<div><button type="button" data-stroke="${i}" title="${escape('定位选区 · '+text+'　'+box)}">${pos}. ${escape(text)}</button><b>${integer(review.changes.per_step[i])} 格</b></div>`;
      }).join('') || '<span>加入预览后可逐步撤销和重做</span>';
      el('history').scrollTop=el('history').scrollHeight;
      const p=review?.project;
      el('totals').textContent=`净变化 ${integer(p?.cells||0)} 格　前景 ${integer(p?.front||0)} · 内层 ${integer(p?.inner||0)}`+
        (hasTerrain?`\n水位 ${integer(p?.water||0)} · 探索 ${integer(p?.explored||0)}`:'');
      controls();
    }
    el('transfer').onclick=()=>{
      if(!alive()||el('transfer').disabled||el('transfer').hidden)return;
      try{note(window.CTWProjectPart(source,'map',review.project),'success');}
      catch(e){note(String(e?.message||e),'error');}
    };
    el('history').onclick=e=>{
      const stepButton=e.target.closest('[data-stroke]');
      if(stepButton){
        const s=steps[Number(stepButton.dataset.stroke)];
        if(!alive()||!s||busy||confirming||observation||picker?.active())return;
        zoomTo(s);setTool('pan');
        el('layer').value=s.layer;layerOptions();
        restoreFilter(s);
        el('target').value=String(s.target);
        range(s);setView(false);
        note(stepButton.title+'。显示当前预览，不重复执行此操作。');
        return;
      }
      const btn=e.target.closest('button[data-fill]');
      if(!btn||busy||confirming||observation||picker?.active())return;
      const match=activeFills().find(f=>f.start===Number(btn.dataset.fill)&&f.origin);
      if(!match)return;
      focusGroup(match.area,match.start);
      note(btn.title.replace('\n',' '));
    };
    async function run(text,fn) {
      if (busy || !alive()) return;
      busy=true; drag=null; controls(); note(text);
      try { await fn(); }
      catch(e) { if (alive()) note(String(e?.message||e),'error'); }
      finally { if (alive()) { busy=false; confirming=false; controls(); } }
    }
    async function preview(next,redo,imported=null,branch=false) {
      let result=null, output=null,verified=null;
      const group=imported?clearCount(imported):next.length&&roomBatch&&!(branch&&!steps.length)?roomBatch.count:0;
      const origin=imported?roomOrigin(imported,group):originFor(group);
      const kept=branch?activeFills():placements;
      const fills=imported?fillGroups(imported,group):kept.filter(g=>g.start+g.count<=next.length);
      if (next.length) {
        next=readSteps(next,group,fills);
        result=await invoke('preview_save_map_copy',{source,steps:next,...grouped(group,fills,origin)});
        if (!alive()) return;
        output=validate(result,next,group,fills);
        verified=reviewedRoom(result,group,origin);
        if (imported) {
          const p=result.project;
          const sameCounts=['cells','front','inner','water','explored'].every(k=>
            (Object.hasOwn(imported,k)?imported[k]:0)===p[k]);
          // Previously blocked drafts carry no candidate digest. Rebuild
          // against this exact file and verify all recorded counts first.
          const legacy=imported.candidate_sha256===null&&!Object.hasOwn(imported,'retained_unused_ids')&&
            (imported.blocked==='存在用量归零的材质，无法保持原字典，只能保存草稿'&&p.retained_unused_ids?.length||
             map.version===2&&imported.blocked==='第二世界格式仅支持查看与保存草稿'&&p.cells>0);
          if (!sameCounts || !legacy && (imported.candidate_sha256!==p.candidate_sha256 ||
              imported.blocked!==p.blocked || JSON.stringify(imported.retained_unused_ids)!==JSON.stringify(p.retained_unused_ids)))
            throw Error('草稿计数、材质或副本摘要与重算结果不一致，原预览已保留');
        }
      }
      if (!alive()) return;
      if (imported || (branch && !steps.length)) roomBatch=null;
      const rebuilt=output?.placements||[];
      placements=imported?rebuilt:[...rebuilt,...kept.filter(g=>g.start>=next.length)];
      steps=next; future=redo; review=result; grid=output;
      if(verified)roomBatch=verified;
      else if(imported && group)roomBatch={imported:true,count:group,layers:next.slice(0,group).reduce((n,s)=>n+areaSize(s),0)};
      const lastFill=rebuilt.at(-1);
      if(imported && (group===steps.length || lastFill&&lastFill.start+lastFill.count===steps.length)){
        const first=lastFill?.start||0;
        const bounds=steps.slice(first).reduce((a,s)=>({left:Math.min(a.left,s.left),right:Math.max(a.right,s.right),
          top:Math.min(a.top,s.top),bottom:Math.max(a.bottom,s.bottom)}));
        focusGroup(lastFill?.area||(!lastFill&&verified?verified.area:bounds),first);
      }else if (imported) {
        const last=steps[steps.length-1];
        el('layer').value=last.layer;layerOptions();
        el('target').value=String(last.target);
        restoreFilter(last);
        range(last);
      }
      if (area) inspect({x:area.left,y:area.top});
      setView(false);
      history();
      note((imported?'草稿已载入。':'')+(review?.changes.per_step.at(-1)===0?'最后一步没有改变任何格子。':'')+notice(),
        review?.project.blocked||bound()||hasRoom()?'warn':'');
    }
    function apply(next,redo,branch=false) {
      run('正在核对原文件并计算变化…',()=>preview(next,redo,null,branch));
    }
    function publish(include_save) {
      if (!review || (include_save && (!confirming || !review.project.candidate_sha256))) return;
      run('正在核对预览并导出…',async()=>{
        const {revision,project}=review;
        const keep=include_save&&el('keep').checked;
        const args={source,steps,revision,include_save,...grouped(groupSize())};
        if(keep)args.keep_original=true;
        const out=await invoke('export_save_map_copy',args);
        if (!alive()) return;
        if (!out?.ok) throw Error(out?.error||'导出失败');
        if (!out.read_only || out.revision!==revision || out.source_sha256!==sha256 || out.cells!==project.cells ||
            typeof out.project_path!=='string' || !out.project_path.endsWith('map-project.json') ||
            (include_save ? out.copy_sha256!==project.candidate_sha256 || !window.CTWCopyFilesMatch(out,file,'map-project.json',keep)
              : out.copy_sha256!==null || out.save_path!==null || out.original_path!=null)) throw Error('返回的文件信息与预览不符，请检查输出目录');
        savedRevision=revision;
        note(include_save?(keep?'已保留原档，可从存档页复核。':'')+'副本和草稿已导出至 '+out.save_path:'草稿已保存至 '+out.project_path,'success');
      });
    }
    function setTool(next) {
      tool=next; drag=null;
      toggle('pan',tool==='pan'); toggle('pick',tool==='pick');
      canvas.style.cursor=tool==='pick'?'crosshair':'grab';
    }
    function magnify(factor,e=null) {
      const box=canvas.getBoundingClientRect(), old=zoom;
      zoom=clamp(zoom*factor,1,24);
      const px=e?e.clientX-box.left-box.width/2:0, py=e?e.clientY-box.top-box.height/2:0;
      dx=px-(px-dx)*zoom/old;
      dy=py-(py-dy)*zoom/old;
      view(); repaint();
    }
    canvas.addEventListener('wheel',e=>{ e.preventDefault(); magnify(e.deltaY<0?1.3:1/1.3,e); },{passive:false});
    canvas.onpointerdown=e=>{
      if (busy || confirming || observation || e.button!==0 || drag) return;
      const p=point(e);
      if (tool==='pick' && !p) return;
      if (tool==='pick' && picker.active()) {picker.setPoint(p.x,p.y);inspect(p);return;}
      drag={id:e.pointerId,p,x:e.clientX,y:e.clientY,dx,dy};
      canvas.setPointerCapture(e.pointerId);
      if (tool==='pick') range({left:p.x,top:p.y,right:p.x,bottom:p.y});
      else canvas.style.cursor='grabbing';
    };
    canvas.onpointermove=e=>{
      const p=point(e,!!drag);
      if (drag && drag.id===e.pointerId) {
        if (tool==='pan') {
          dx=drag.dx+e.clientX-drag.x; dy=drag.dy+e.clientY-drag.y;
          repaint();
        } else {
          const {x,y}=drag.p;
          range({left:Math.min(p.x,x),top:Math.min(p.y,y),right:Math.max(p.x,x),bottom:Math.max(p.y,y)});
        }
      }
      inspect(p);
    };
    canvas.onpointerup=canvas.onpointercancel=canvas.onlostpointercapture=e=>{
      if (drag?.id===e.pointerId) setTool(tool);
    };
    for (const k of coords) el(k).oninput=()=>range(readRange(),false);
    for (const k of ['layer','filter','target']) el(k).onchange=()=>{
      if (k==='layer') {layerOptions();repaint(true);}
      controls();
    };
    el('add').onclick=()=>{
      if (!area || !el('target').value) return;
      const f=el('filter').value;
      const skip=el('skip').checked&&!terrainLayer(activeLayer());
      const filter=skip?{skip_fixed:f==='any'?null:Number(f)}:f==='any'?'any':{only:Number(f)};
      const step={layer:activeLayer(),...readRange(),filter,target:Number(el('target').value)};
      apply([...steps,step],[],true);
    };
    el('undo').onclick=()=>{
      const end=activeFills().at(-1);
      const n=end&&end.start+end.count===steps.length?end.count:hasRoom()&&steps.length===roomBatch.count?roomBatch.count:1;
      apply(steps.slice(0,-n),[...future,...steps.slice(-n).reverse()]);
    };
    el('redo').onclick=()=>{
      const n=placements.find(g=>g.start===steps.length)?.count||(!steps.length&&roomBatch?roomBatch.count:1);
      apply([...steps,...future.slice(-n).reverse()],future.slice(0,-n));
    };
    el('all').onclick=()=>range({left:0,top:0,right:w-1,bottom:h-1});
    el('pan').onclick=()=>setTool('pan');
    el('pick').onclick=()=>setTool('pick');
    el('out').onclick=()=>magnify(1/1.5);
    el('in').onclick=()=>magnify(1.5);
    el('fit').onclick=()=>{ zoom=1; dx=dy=0; repaint(); };
    el('original').onclick=()=>setView(true);
    el('copy').onclick=()=>setView(false);
    el('draft').onclick=()=>publish(false);
    el('check').onclick=()=>el('check-file').click();
    el('check-file').onchange=()=>{
      const chosen=el('check-file').files?.[0], current=review;
      el('check-file').value='';
      if (!chosen || !current?.project.candidate_sha256 || busy || confirming || observation || picker.active()) return;
      run('正在核对文件与原档…',async()=>{
        const actual=await window.CTWCopyDigest(chosen,size,source.sha256,current.project.candidate_sha256);
        if (!alive() || current!==review) return;
        const fresh=await invoke('preview_save_map_copy',{source,steps,...grouped(groupSize())});
        if (!alive() || current!==review) return;
        validate(fresh,steps,groupSize(),activeFills());
        reviewedRoom(fresh,groupSize(),originFor(groupSize()));
        if (fresh.revision!==current.revision || fresh.project.candidate_sha256!==actual)
          throw Error('原档或步骤已变化，请重新读取后核对');
        note(`已核对 ${chosen.name}，SHA-256 与当前 ${countLabel()}预览一致。游戏加载未验证。`,'success');
      });
    };
    el('room').onclick=()=>{
      if (!dirty() || window.confirm('生成对照会替换当前未保存的草稿。是否继续选择文件？')) el('room-file').click();
    };
    el('room-file').onchange=()=>{
      const file=el('room-file').files?.[0];el('room-file').value='';
      if (!file || busy || confirming || observation || picker.active()) return;
      if (file.size>48*1024*1024) return note('生成对照文件超过 48 MB。','error');
      observation=file;
      note('选择要从副本中回退的新增图层。已有、被替换的图层和独立对象保留。','warn');
      controls();
    };
    function evidenceMask(data,proof,group,computed,scope){
      const c=data.changes,area=proof?.area;
      if(!hash(proof?.revision)||proof.revision!==group.revision||proof.scope!==scope||
        proof.width!==w||proof.height!==h||proof.matched_cells!==w*h||!validRange(area)||
        ![proof.unchanged,proof.replaced,proof.anchors_kept,proof.added_front,proof.added_inner].every(n=>Number.isSafeInteger(n)&&n>=0)||
        proof.can_delete!==false||proof.same_world_confirmed!==false||proof.objects_edited!==0||
        !proof.anchors_kept||typeof proof.label!=='string'||!proof.label||proof.label.length>256||
        c.terrain.length||!c.cells.length||c.front!==(scope==='inner'?0:proof.added_front)||
        c.inner!==(scope==='front'?0:proof.added_inner)) throw Error('生成对照与地图复核结果不一致。');
      const marks=new Set(),orig=group.before?.world,later=group.after?.baseline;
      if (!Array.isArray(orig?.tiles)||orig.tiles.length!==tiles.length||!Array.isArray(later?.outline?.expected)||
          later.label!==proof.label||later.outline.objects?.length!==proof.anchors_kept||
          [orig,later.world].some(a=>a?.height!==h||a.width!==w)||
          later.world?.tiles?.length!==tiles.length||!coords.every(k=>area[k]===later.outline.area?.[k]))
        throw Error('结构对照缺少图层记录。');
      const localWidth=area.right-area.left+1;
      const used=new Set();
      for(const [i,front,inner] of later.outline.expected){
        if(!Number.isSafeInteger(i)||i<0||i>=areaSize(area)||used.has(i)) throw Error('轮廓坐标重复或越界。');
        used.add(i);
        const pos=(area.top+Math.floor(i/localWidth))*w+area.left+i%localWidth;
        for(const [side,id] of [front,inner].entries()){
          if(id===null||orig.tiles[pos]?.[side]!==EMPTY||scope!=='both'&&scope!==(side?'inner':'front'))continue;
          if(later.world.tiles[pos]?.[side]!==id||tiles[pos]?.[side]===EMPTY||marks.has(pos*2+side))throw Error('新增图层记录重复或不完整。');
          marks.add(pos*2+side);
        }
      }
      checkClearMask(data,marks,computed,'新增图层');
    }
    function checkClearMask(data,marks,computed,kind){
      const c=data.changes;
      if(marks.size!==c.front+c.inner)throw Error(kind+'数量与原对照不一致。');
      const pending=new Set(marks);
      for(const s of data.project.steps){
        const side=s.layer==='front'?0:1;
        for(let y=s.top;y<=s.bottom;y++)for(let x=s.left;x<=s.right;x++){
          const i=y*w+x;
          if(!pending.delete(i*2+side)||tiles[i][side]!==s.filter.only)
            throw Error('操作区段超出已核对的'+kind+'。');
        }
      }
      if(pending.size)throw Error('操作区段遗漏了'+kind+'。');
      for(const [i] of c.cells)for(let side=0;side<2;side++){
        const value=computed.tiles[i][side];
        if(value===tiles[i][side])continue;
        if(value!==EMPTY||!marks.delete(i*2+side))
          throw Error(kind==='新增图层'?'副本涉及非新增位置，已停止预览。':'副本涉及未选位置，已停止预览。');
      }
      if(marks.size)throw Error('副本的'+kind+'回退不完整。');
    }
    async function startOutline(){
      const {template_key,scope,counts,area,label,registration,anchors_kept,marks}=outline;
      const data=await invoke('preview_room_layer_copy',{source,template_key,scope});
      if(!alive())return;
      if(!data?.ok)throw Error(data?.error||'无法读取房间图层。');
      const n=clearCount(data.project),proof=data.outline,plan=proof?.selection;
      if(!n||n!==data.project.steps.length||data.project.blocked!==null||
          proof?.template_key!==template_key||proof.label!==label||proof.live!==false||proof.can_delete!==false||
          proof.ownership_confirmed!==false||proof.verified_rollback!==true||proof.objects_edited!==0||
          plan?.registration!==registration||plan.scope!==scope||plan.anchors_kept!==anchors_kept||
          !validRange(plan.area)||!coords.every(k=>plan.area[k]===area[k])||
          !Object.keys(counts).every(k=>counts[k]===plan[k])||data.changes?.terrain?.length!==0||
          data.changes.front!==counts.front||data.changes.inner!==counts.inner)
        throw Error('房间登记、保护范围或图层数量与所选轮廓不符。');
      const next=readSteps(data.project.steps,n),output=validate(data,next,n);
      checkClearMask(data,new Set(marks),output,'匹配图层');
      const verified=reviewedRoom(data,n,{template_key,scope});
      if(verified.label!==label||verified.layers!==marks.size||verified.overlap!==counts.overlap||
        verified.occupied!==counts.occupied||!coords.every(k=>verified.area[k]===area[k])||
        data.verified_room.selection.registration!==registration||data.verified_room.selection.anchors_kept!==anchors_kept)
        throw Error('房间来源与匹配轮廓不一致。');
      roomBatch=verified;
      steps=next;review=data;grid=output;
      focusGroup(area);history();note(notice(),'warn');
    }
    function zoomTo(a){
      const cw=canvas.clientWidth,ch=canvas.clientHeight;
      const fit=Math.min(cw/w,ch/h);
      const usable=pending?Math.max(1,ch-60):ch;
      zoom=fit?clamp(Math.min(cw/(a.right-a.left+5),usable/(a.bottom-a.top+5))/fit,1,24):1;
      dx=(w-a.right-a.left-1)*fit*zoom/2;dy=(h-a.bottom-a.top-1)*fit*zoom/2+(pending?18:0);
    }
    function focusGroup(a,first=0){
      zoomTo(a);
      el('layer').value=steps[first].layer;layerOptions();
      el('filter').value='any';
      setTool('pan');range(null);setView(false);
      inspect({x:steps[first].left,y:steps[first].top});
    }

    function verifyLocations(p){
      const refs=p.object_locations,skip=p.object_skipped;
      if(refs===null&&skip===null&&p.object_issues==null)return;
      const a=p.area,seen=new Set(),atCell=new Map();
      if(!Array.isArray(refs)||!hasKeys(skip,['invalid','outside','duplicate','unselected'])||
        !Object.values(skip).every(n=>Number.isSafeInteger(n)&&n>=0&&n<=4096)||
        Object.values(skip).reduce((s,n)=>s+n,refs.length)>4096||skip.duplicate===1||
        (skip.unselected>0&&!p.request.variant))throw Error('模板对象列表或跳过记录无效。');
      for(const m of refs){
        if(!hasKeys(m,['id','name','col','row','present'])||typeof m.name!=='string'||!m.name||m.name.length>512||
          typeof m.id!=='string'||!/^[a-z][a-z0-9_.-]{0,63}$/.test(m.id)||
          ![m.col,m.row,m.present].every(Number.isSafeInteger)||m.col<a.left||m.row<a.top||m.col>a.right||m.row>a.bottom||
          m.present<0||m.present>20000)throw Error('模板对象的位置或数量与预览不一致。');
        const pos=m.row*w+m.col,key=m.id+'@'+pos;
        if(seen.has(key)||(atCell.has(pos)&&atCell.get(pos)!==m.present))
          throw Error('模板对象存在重复或冲突的位置。');
        seen.add(key);atCell.set(pos,m.present);
      }
      if([...atCell.values()].filter(n=>n>0).length>p.fixed_cells)throw Error('模板对象与存档占用格数不符。');
      if(p.object_issues===undefined)return;
      const issues=p.object_issues,counts={invalid:0,outside:0,duplicate:0},groups=new Map();
      const fail=()=>{throw Error('模板对象的异常记录与跳过数量不一致。');};
      if(!Array.isArray(issues)||issues.length!==skip.invalid+skip.outside+skip.duplicate)fail();
      let prior=0;
      const total=refs.length+issues.length+skip.unselected;
      for(const item of issues){
        if(!hasKeys(item,['id','name','record','pixels','relative','reason'])||
            typeof item.id!=='string'||!/^[a-z][a-z0-9_.-]{0,63}$/.test(item.id)||
            typeof item.name!=='string'||!item.name||item.name.length>512||
            !Number.isInteger(item.record)||item.record<=prior||item.record>total||
            !Array.isArray(item.pixels)||item.pixels.length!==2||!item.pixels.every(v=>v===null||Number.isFinite(v))||
            typeof item.reason!=='string'||!Object.hasOwn(counts,item.reason))fail();
        prior=item.record;
        counts[item.reason]++;
        if(item.reason!=='invalid'&&!item.pixels.every(n=>Number.isInteger(n)&&n>=30&&n<24000&&n%60===30))fail();
        if(item.reason!=='duplicate'){
          if(item.relative!==null)fail();
          continue;
        }
        if(!Array.isArray(item.relative)||item.relative.length!==2||!item.relative.every(n=>Number.isInteger(n)&&n>=0))fail();
        const [dx,dy]=item.relative;
        const key=item.id+'@'+((a.top+dy)*w+a.left+dx);
        if(dx>a.right-a.left||dy>a.bottom-a.top||seen.has(key))fail();
        groups.set(key,(groups.get(key)||0)+1);
      }
      if(Object.keys(counts).some(k=>counts[k]!==skip[k])||[...groups.values()].some(n=>n<2))fail();
    }
    function selectedIssue(){
      const key=el('locations').value;
      return key.startsWith('issue-')?pending?.data.placement.object_issues?.[Number(key.slice(6))]:null;
    }
    function describeIssue(issue,area){
      const problem={invalid:'坐标无效',outside:'布局外',duplicate:'同名同格重复'}[issue.reason];
      const label=`原图第 ${issue.record} 条 · ${issue.name} · ${problem}`;
      const raw='原图像素 ('+issue.pixels.map(n=>n===null?'未知':n).join(', ')+')';
      return label+' · '+raw+(issue.relative?
        ` · 重复位置 (${area.left+issue.relative[0]}, ${area.top+issue.relative[1]})，未计入有效对象`:' · 未映射到地图');
    }
    function showLocations(refs,issues=[],area){
      const menu=el('locations');
      menu.replaceChildren();
      menu.hidden=!refs?.length&&!issues?.length;
      el('all').hidden=!menu.hidden;
      if(menu.hidden)return;
      menu.add(new Option('模板对象 '+refs.length+(issues.length?' · 异常 '+issues.length:'')+' · 隐藏',''));
      if(refs.length)menu.add(new Option('全部位置 · '+refs.length,'all'));
      refs.forEach((m,i)=>{
        const text=m.name+' ('+m.col+', '+m.row+')'+(m.present?' · 已有 '+m.present+' 个固定对象':'');
        const hint=pending?.trial?.rows[i];
        const op=new Option(text+(hint?' · '+hint:''),String(i));op.title=text+' · '+m.id+(hint?' · '+hint:'');menu.add(op);
      });
      if(issues.length){
        const group=document.createElement('optgroup');
        group.label='异常记录 · 仅供核对';
        issues.forEach((m,i)=>{
          const reason={invalid:'坐标无效',outside:'布局外',duplicate:'重复'}[m.reason];
          const op=new Option(`第 ${m.record} 条 · ${reason} · ${m.name}`,'issue-'+i);
          op.title=describeIssue(m,area)+' · '+m.id;
          group.append(op);
        });
        menu.append(group);
      }
      menu.value='';
      menu.title='选择后标出位置。只供核对，不生成对象。';
    }
    function inspectLocation(){
      const menu=el('locations'),p=pending?.data.placement;
      if(!p?.object_locations?.length&&!p?.object_issues?.length)return;
      const selected=menu.value;
      if(selected===''||showOriginal){
        inspect({x:p.area.left,y:p.area.top});
        menu.title='选择后标出位置。只供核对，不生成对象。';
      }else if(selectedIssue()){
        const m=selectedIssue();
        if(m.relative){
          const {scale}=view();
          dx=(w/2-p.area.left-m.relative[0]-.5)*scale;
          dy=(h/2-p.area.top-m.relative[1]-.5)*scale;
        }
        el('point').textContent=el('point').title=menu.title=describeIssue(m,p.area);
      }else if(selected==='all'){
        zoomTo(p.area);
        el('point').textContent=el('point').title=menu.title='模板位置仅供核对 · 青色菱形表示同格未见固定对象，红色空心菱形表示已有固定对象。';
      }else{
        const m=p.object_locations[Number(selected)];
        if(!m)return;
        const {scale}=view();
        dx=(w/2-m.col-.5)*scale;dy=(h/2-m.row-.5)*scale;
        menu.title=menu.selectedOptions[0].title;
        inspect({x:m.col,y:m.row});
        if(pending.trial)el('point').textContent=el('point').title='模板 · '+m.name+' · '+pending.trial.rows[Number(selected)]+'　'+el('point').textContent;
      }
      repaint();
    }
    el('locations').onchange=()=>{if(!busy&&!showOriginal)inspectLocation();};
    async function stagePlacement(row,request,shape){
      const clear=groupSize(), existing=activeFills(), previous=grid;
      const data=await invoke('preview_template_copy',{source,steps,...grouped(clear,existing),filename:row.file,request});
      if(!alive()||!picker.active())return;
      if(!data?.ok)throw Error(data?.error||'无法放置此模板');
      const p=data.placement,area=p?.area,list=fillGroups(data.project,clear);
      const last=list.at(-1);
      if(data.project?.clear_segments!==review?.project.clear_segments||list.length!==existing.length+1||
        last.start!==steps.length||last.start+last.count!==data.project.steps.length||
        !sameFills(list.slice(0,-1),existing)||
        p?.file!==row.file||p?.name!==row.name||!hash(p.template_sha256)||p.objects_edited!==0||
        !hasKeys(p.request,Object.keys(request))||!Object.keys(request).every(k=>p.request[k]===request[k])||
        ![p.examined,p.unchanged,p.added_front,p.added_inner].every(n=>Number.isSafeInteger(n)&&n>=0&&n<=2*tiles.length)||
        !Number.isSafeInteger(p.fixed_cells)||p.fixed_cells<0||p.fixed_cells>Math.min(20000,tiles.length)||
        !Number.isSafeInteger(p.object_conflicts)||p.object_conflicts<0||p.object_conflicts>=p.examined||
        (!p.fixed_cells&&p.object_conflicts)||p.examined>(w-shape.width+1)*(h-shape.height+1)||
        !p.examined||!validRange(area)||area.right-area.left+1!==shape.width||area.bottom-area.top+1!==shape.height||
        (!request.nearest&&(area.left!==request.left||area.top!==request.top||p.examined!==1)))
        throw Error('放置预览与模板、坐标或已有分组不一致。');
      verifyLocations(p);
      if(!sameSource(last.origin,{start:steps.length,file:row.file,template_sha256:p.template_sha256,
        left:area.left,top:area.top,variant:request.variant,scope:request.scope}))
        throw Error('模板来源和本次放置不一致。');
      const next=readSteps(data.project.steps,clear,list);
      if(JSON.stringify(next.slice(0,steps.length))!==JSON.stringify(steps))
        throw Error('预览改变了更早的操作，已保留原草稿。');
      const output=validate(data,next,clear,list);
      reviewedRoom(data,clear,originFor(clear));
      for(const k of ['water','explored']){
        const a=output.environment?.[k], b=(previous?.environment||env)?.[k];
        if(a!==b&&(!a||!b||a.length!==b.length||a.some((v,i)=>v!==b[i])))throw Error('放置不能改变环境图层。');
      }
      let front=0,inner=0;
      for(const s of next.slice(steps.length)){
        if((request.scope!=='both'&&s.layer!==request.scope)||s.left<area.left||s.top<area.top||s.right>area.right||s.bottom>area.bottom)
          throw Error('放置区段超出所选图层或模板边界。');
        if(s.layer==='front')front+=areaSize(s);else inner+=areaSize(s);
      }
      if(p.added_front!==front||p.added_inner!==inner||!front&&!inner||front+inner+p.unchanged>areaSize(area)*(request.scope==='both'?2:1))
        throw Error('预览与新增图层数量不一致。');
      const checked=output.placements.at(-1);
      if(data.verified_placements.at(-1).name!==row.name||checked.unchanged!==p.unchanged||!coords.every(k=>checked.area[k]===area[k]))
        throw Error('放置明细与模板复核结果不一致。');
      const trial=p.object_trial?.rows?window.CTWObjectTrial.verify(p.object_trial,p.object_locations,data.project.candidate_sha256,data.objects?.records):null;
      pending={next,output,data,fills:output.placements,trial};
      showLocations(p.object_locations,p.object_issues||[],area);
      zoomTo(area);setTool('pan');setView(false);
      inspect({x:area.left,y:area.top});
      return pending;
    }
    function resetPlacement(){
      el('layout').hidden=true;
      showLocations(null);
      pending=null;
      ({zoom,dx,dy}=back);
      setView(back.original);
      el('point').textContent=el('point').title=picker.active()?'滚轮缩放 · 切换到取点后，单击设置模板左上角':back.point;
    }
    function cancelPlacement(){
      picker.close();resetPlacement();setTool(back.tool);back=null;
    }
    function commitPlacement({next,output,data,fills}){
      if(!steps.length)roomBatch=null;
      placements=fills;
      showLocations(null);
      pending=back=null;
      steps=next;future=[];review=data;grid=output;
      focusGroup(data.placement.area,fills.at(-1).start);
      history();note(notice(),data.project.blocked?'warn':'success');
    }
    picker=window.CTWMapTemplate({host,source,w,h,invoke,el,alive,note,run,
      show:stagePlacement,reset:resetPlacement,commit:commitPlacement,
      viewSide:k=>{back.side=k;repaint(true);}});
    el('layout').title='只把本次模板中通过整档演练的对象落点另存为独立布局，地图草稿保持原样';
    el('layout').onclick=()=>{
      const selected=pending,button=el('layout');
      if(!alive()||busy||!picker.active()||button.hidden||!selected?.trial)return;
      const trial=selected.data.placement.object_trial;
      window.CTWTrialFrom({host,button,invoke,current:()=>alive()&&picker.active()&&pending===selected,
        origin:{kind:'layout',source,selection:{template:selected.data.project},revision:trial.layout_revision}});
    };
    el('template').onclick=()=>{
      if(busy||confirming||observation||picker.active())return;
      back={zoom,dx,dy,original:showOriginal,point:el('point').textContent,tool,side:'front'};
      picker.open(area);
    };
    function loadObserved(scope){
      const file=observation;
      if(!file||busy||confirming)return;
      observation=null;
      run('正在校验生成前后记录并比对存档全图…',async()=>{
        const document=await file.text();
        let group;
        try { group=JSON.parse(document); } catch { throw Error('生成对照不是有效的 JSON 文件。'); }
        if(group?.format!=='ctw-room-pair/1')throw Error('请选择生成对照导出的 room-pair 文件。');
        if(!alive())return;
        const data=await invoke('preview_generation_copy',{source,document,scope});
        if(!alive())return;
        if(!data?.ok)throw Error(data?.error||'无法核对生成对照');
        const n=clearCount(data.project);
        if(!n||n!==data.project.steps.length)throw Error('生成对照的清空区段不完整。');
        const next=readSteps(data.project.steps,n),proof=data.evidence;
        const output=validate(data,next,n);
        reviewedRoom(data,n,null);
        evidenceMask(data,proof,group,output,scope);
        roomBatch={...proof,count:next.length,layers:data.changes.front+data.changes.inner};
        placements=[];steps=next;future=[];review=data;grid=output;
        focusGroup(proof.area);history();
        note(notice(),'warn');
      });
    }
    for(const side of ['front','inner','both'])el(side).onclick=()=>loadObserved(side);
    el('save').onclick=()=>{
      if (!review?.project.candidate_sha256) return;
      el('keep').checked=false;
      confirming=true; controls();
      note(`将导出 ${file} 和 JSON 草稿，净变化 ${integer(review.project.cells)} 格（${countLabel()}）。`+
        objectNotice()+secondaryNotice()+roomNotice()+(bound()?caveat():map.version===2?'':'只包含已加入预览的操作，未验证游戏加载。'),'warn');
    };
    el('cancel').onclick=()=>{ if(picker.active())cancelPlacement();observation=null; confirming=false; controls(); note(notice(),hasRoom()||bound()?'warn':''); };
    el('confirm').onclick=()=>publish(true);
    const dirty=()=>review && savedRevision!==review.revision;
    el('import').onclick=()=>{
      if (!dirty() || window.confirm('当前预览尚未保存，导入后会替换这些步骤。继续吗？')) el('file').click();
    };
    el('file').onchange=()=>{
      const selected=el('file').files?.[0];
      el('file').value='';
      if (!selected || confirming || observation || busy || picker.active()) return;
      run('正在读取草稿…',async()=>{
        if (selected.size>2*1024*1024) throw Error('草稿超过 2 MB');
        let parsed;
        try { parsed=JSON.parse(await selected.text()); } catch { throw Error('草稿不是有效的 JSON 文件'); }
        if (!alive()) return;
        const fields=['format','file','source_sha256','steps','cells','front','inner','candidate_sha256','blocked'];
        if(clearCount(parsed))fields.push('clear_segments');
        if(roomOrigin(parsed,clearCount(parsed)))fields.push('room_source');
        if(fillGroups(parsed,clearCount(parsed)).length)fields.push('fill_groups');
        if(Object.hasOwn(parsed,'placement_sources'))fields.push('placement_sources');
        if(!Array.isArray(parsed?.steps)||!parsed.steps.length)throw Error('草稿没有操作记录。');
        if (!(hasKeys(parsed,fields)||hasKeys(parsed,[...fields,'water','explored'])||
              hasKeys(parsed,[...fields,'water','explored','retained_unused_ids'])) ||
            parsed.format!==FORMAT || parsed.file!==file || parsed.source_sha256!==sha256)
          throw Error('草稿格式或原文件摘要不匹配，请选择对应的存档地图');
        await preview(parsed.steps,[],parsed);
      });
    };
    const overlay=host.closest('.dialog-overlay');
    overlay.addEventListener('click',e=>{
      if(host.inert)return;
      if (e.target!==overlay && !e.target.closest('[data-action="close-dialog"]')) return;
      if (busy || (dirty() && !window.confirm('当前预览尚未保存，确定关闭并丢弃吗？'))) {
        e.preventDefault(); e.stopImmediatePropagation();
      }
    },true);
    el('layer').value=layer==='inner'?'inner':'front';
    layerOptions();
    if (material!=null) el('filter').value=String(material);
    const x=(index??0)%w, y=Math.floor((index??0)/w);
    setTool('pan');
    range(index==null?null:{left:x,top:y,right:x,bottom:y});
    history(); note(notice());
    if(outline){
      const button=document.createElement('button');
      button.className='btn';button.id='mc-return';button.textContent='返回房间';
      host.closest('.dialog').querySelector('.dialog-head [data-action="close-dialog"]').before(button);
      button.onclick=()=>{
        if(!busy&&alive()&&(!dirty()||window.confirm('当前预览尚未保存，返回房间并丢弃这些步骤？')))outline.back();
      };
      run('正在核对房间、图层与独立对象…',startOutline);
    }
  };
})();
