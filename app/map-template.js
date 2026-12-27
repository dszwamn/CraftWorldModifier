// Optional template picker for the independent save editor. Catalog rows
// are hints. Only an explicit request can fetch and stage local geometry.
(() => {
  'use strict';
  window.CTWMapTemplate=({host,source,w,h,invoke,el,alive,note,run,show,reset,commit,viewSide})=>{
    el('editor').insertAdjacentHTML('afterend',`<aside id="mc-placement" class="mc-placement" hidden>
      <div class="mc-row"><strong>放置结构图层</strong><span id="mc-found"></span></div>
      <div class="mt-search">
        <input id="mc-search" type="search" aria-label="搜索结构" placeholder="搜索名称、分类或文件名" maxlength="128">
        <label title="按本图的材质字典和尺寸筛选，空位在预览时核对"><input type="checkbox" checked id="mc-match">材质匹配</label>
      </div>
      <label class="mt-field">放置图层<select id="mc-scope">
        <option value="both">前景和内层</option><option value="front">仅前景</option><option value="inner">仅内层</option>
      </select></label>
      <select id="mc-files" aria-label="结构模板" size="5"></select>
      <div id="mc-shape" class="mt-info"></div>
      <label id="mc-variants" class="mt-field" hidden>分段组合<select id="mc-variant"></select></label>
      <div class="mt-xy">
        <label>左上 X<input id="mc-x" min="0" max="${w-1}" step="1" type="number"></label>
        <label>左上 Y<input id="mc-y" min="0" max="${h-1}" step="1" type="number"></label>
      </div>
      <div class="mt-xy">
        <button class="btn" id="mc-near" title="按距离查找，避开已有材质和固定对象所在格">查找附近空位</button>
        <button class="btn soft" id="mc-stage">按坐标预览</button>
      </div>
      <div class="mt-info" id="mc-summary" aria-live="polite"></div>
      <div class="mc-row"><div class="segmented">
        <button id="mc-see-front" aria-pressed="false">前景</button>
        <button id="mc-see-inner" aria-pressed="false">内层</button>
      </div><button class="btn primary" id="mc-accept" disabled>加入草稿</button></div>
    </aside>`);
    let rows=null,staged=null,busy=false;
    const box=el('placement');
    const active=()=>!box.hidden;
    const option=(s,v)=>new Option(s,v);
    const scope=()=>el('scope').value;
    const picked=()=>rows?.find(row=>row.file===el('files').value);
    const variant=()=>el('variant').value?Number(el('variant').value):null;
    const manual=item=>[3,4,16].includes(item?.choices.length);
    const manualLabel=(count,n)=>{
      if(count===3)return '右侧 '+(n+1);
      if(count===4)return '左 '+(Math.floor(n/2)+1)+' · 右 '+(n%2+1);
      return '左 '+(Math.floor(n/8)+1)+' · 中 '+(Math.floor(n/2)%4+1)+' · 右 '+(n%2+1);
    };
    const shape=()=>picked()?.choices[(variant()||1)-1];
    const position=()=>({left:el('x').valueAsNumber,top:el('y').valueAsNumber});
    const valid=()=>['x','y'].every(k=>el(k).value!==''&&el(k).checkValidity()&&Number.isSafeInteger(el(k).valueAsNumber));
    const validChoice=c=>c && ['width','height'].every(k=>Number.isInteger(c[k])&&c[k]>0&&c[k]<=400)
      && ['both','front','inner'].every(k=>typeof c[k]==='boolean');
    const matches=c=>c[scope()];
    const hint=()=>note('只填空白层，避开固定对象所在格。切换到“取点”可选左上角。');
    function controls(working){
      busy=working;
      if(!active())return;
      for(const item of box.querySelectorAll('input,select,button'))item.disabled=busy;
      const ready=!!picked()&&!!shape()&&(picked().choices.length===1||!!variant())&&valid();
      el('near').disabled=el('stage').disabled=busy||!ready;
      el('accept').disabled=busy||!staged;
    }
    function side(k){
      for(const s of ['front','inner']){
        const b=el('see-'+s);
        b.classList.toggle('active',k===s);
        b.setAttribute('aria-pressed',String(k===s));
      }
      viewSide(k);
    }
    function invalidate(){
      el('layout').hidden=true;
      if(staged) reset();
      staged=null;
      el('summary').textContent='预览后再加入草稿，每次放置可整组撤销。';
      el('summary').classList.remove('ready');
      hint();controls(busy);
    }
    function describe(){
      invalidate();
      const item=picked(),c=shape(),grouped=item?.choices.length>1;
      const desc=el('shape');
      desc.textContent=!item?(el('files').options.length?'请选择一种模板':'没有匹配项，可调整图层或取消筛选'):
        !c?'该模板的分段规则尚未核实':grouped&&!variant()?'请选择分段组合，原图包含多个布局':
          `${c.width} × ${c.height} · ${matches(c)?'材质匹配':'缺少材质、图层或尺寸不符'} · ${item.file}`;
      desc.title=desc.textContent;
      if(manual(item)){
        el('summary').textContent='每组手选一段，保留固定部分。游戏的抽取、重复规则未核实。';
      }
    }
    function selected(){
      const item=picked(),choices=item?.choices||[];
      const variants=el('variant');
      const segmented=choices.length>1;
      el('variants').hidden=!segmented;
      variants.replaceChildren(option('选择组合…',''));
      if(segmented)choices.forEach((c,i)=>{
        const name=manual(item)?manualLabel(choices.length,i):'组合 '+(i+1);
        if(!el('match').checked||matches(c))
          variants.add(option(`${name}　${c.width} × ${c.height}${matches(c)?'':'　不匹配'}`,i+1));
      });
      variants.value='';
      describe();
    }
    function filter(){
      const query=el('search').value.toLowerCase().trim();
      const items=rows.filter(row=>(!el('match').checked||row.choices.some(matches))&&row.query.includes(query));
      const list=el('files'),prior=list.value;
      const options=items.map(item=>{
        const label=(item.choices.some(matches)?'':'· ')+item.name;
        const op=option(label,item.file);
        op.title=item.name+'　'+item.file;
        return op;
      });
      list.replaceChildren(...options);
      list.value=items.some(r=>r.file===prior)?prior:'';
      el('found').textContent=items.length+' / '+rows.length;
      selected();
    }
    function setPoint(x,y){
      if(!active()||busy)return;
      el('x').value=x;el('y').value=y;
      invalidate();
    }
    function open(origin){
      run('正在核对本图材质和可选组合…',async()=>{
        if(!rows){
          const data=await invoke('get_template_copy_options',{source});
          if(!alive())return;
          if(!data?.ok)throw Error(data?.error||'模板目录不可用');
          const seen=new Set();
          if(data.read_only!==true||data.source_sha256!==source.sha256||!Array.isArray(data.rows)||
             !data.rows.length||data.rows.length>5000)throw Error('模板目录与原存档不符。');
          rows=data.rows.map(r=>{
            if(!r||!['file','name','category'].every(k=>typeof r[k]==='string'&&r[k].length<=512)||
               !r.file.endsWith('.map')||seen.has(r.file)||!Array.isArray(r.choices)||
               ![0,1,3,4,16,24].includes(r.choices.length)||!r.choices.every(validChoice))
              throw Error('模板目录缺少有效的图层记录。');
            seen.add(r.file);
            return {...r,query:(r.name+' '+r.category+' '+r.file).toLowerCase()};
          });
        }
        el('point').textContent=el('point').title='滚轮缩放 · 切换到取点后，单击设置模板左上角';
        el('editor').hidden=true;
        box.hidden=false;
        if(origin||!el('x').value||!el('y').value){
          el('x').value=origin?.left??0;el('y').value=origin?.top??0;
        }
        filter();
        side(scope()==='inner'?'inner':'front');
        el('search').focus();
      });
    }
    function close(){
      el('layout').hidden=true;
      staged=null;
      box.hidden=true;
      el('editor').hidden=false;
    }
    function ask(nearest){
      const row=picked();
      if(!active()||busy||!valid()||!row||el(nearest?'near':'stage').disabled)return;
      const request={...position(),nearest,scope:scope(),variant:variant()};
      invalidate();
      run(nearest?'正在按距离寻找可放置的位置…':'正在核对本机模板与目标坐标…',async()=>{
        const next=await show(row,request,shape());
        if(!alive()||!active()||!next)return;
        staged=next;
        const p=next.data.placement;
        el('x').value=p.area.left;el('y').value=p.area.top;
        side(p.added_front?'front':'inner');
        el('summary').textContent=`新增前景 ${p.added_front} · 内层 ${p.added_inner}　相同 ${p.unchanged}`;
        el('summary').classList.add('ready');
        const avoided=p.object_conflicts?'，跳过 '+p.object_conflicts+' 个起点':'';
        const s=p.object_skipped;
        const reasons=s&&[['坐标无效',s.invalid],['越界',s.outside],['重复',s.duplicate],['未选段',s.unselected]]
          .filter(([,n])=>n).map(([text,n])=>text+' '+n).join('、');
        const markerTip=s===null?'模板对象位置未核实。':reasons?'对象未标出 · '+reasons+'。':'';
        const trial=next.trial?.summary||p.object_trial?.error||'';
        note(`仅预览 · 左上角 (${p.area.left}, ${p.area.top}) · 固定对象占 ${p.fixed_cells} 格${avoided}。${markerTip}${trial}不生成独立对象。`,'warn');
      });
    }
    el('search').oninput=filter;
    el('match').onchange=filter;
    el('scope').onchange=()=>{filter();side(scope()==='inner'?'inner':'front');};
    el('files').onchange=selected;
    el('variant').onchange=describe;
    el('x').oninput=el('y').oninput=invalidate;
    el('stage').onclick=()=>ask(false);
    el('near').onclick=()=>ask(true);
    el('see-front').onclick=()=>side('front');
    el('see-inner').onclick=()=>side('inner');
    el('accept').onclick=()=>{
      if(!staged||busy)return;
      const snapshot=staged;
      close();commit(snapshot);
    };
    return {active,open,close,controls,setPoint};
  };
})();
