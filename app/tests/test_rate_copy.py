"""Small-window layout, cross-page choices, unchanged rows and stale replies."""
import argparse
import json
from pathlib import Path
from test_live_data import APP, CHROME, INIT, fixtures, sync_playwright


def scenario(browser, output, width, height):
    f = fixtures()
    f["connection_status"].update(read_only_build=27408575)
    file = 'mods/含有中文 & 空格的测试目录/data/blocks_2.xml'
    rows = [dict(file=file, file_revision='1'*64, index=i, id=f'dirt_{i}', name='泥土基础区块',
                 field='dig', before='1' if i == 0 else '4') for i in range(84)]
    base = dict(file='data/creatures.xml', file_revision='2'*64, name='矮人', field='capacity', before='3')
    rows.extend([dict(base, id='worker', index=0), dict(base, id='worker_female', index=1)])
    catalog = dict(ok=True, read_only=True, applied=False, total=len(rows), limit=6000,
                   rows=rows, warnings=[], files=2)
    f['get_rate_copy_catalog'] = catalog

    def choice(row):
        return dict({k: v for k, v in row.items() if k != 'name'}, value='0.5', fixed=False)

    file_data = dict(file=file, original='1'*64, copy='3'*64, bytes=1234, fields=83)
    project = dict(format='ctw-rate-copy/1', fields=83, files=[file_data],
                   changes=[dict(choice(r), after='2') for r in rows[1:84]])
    report = dict(ok=True, read_only=True, applied=False, verified_rollback=True,
                  document=dict(revision='4'*64, project=project), unchanged=[choice(rows[0])])
    f['preview_rate_copy'] = report
    page = browser.new_page(viewport={'width': width, 'height': height})
    page.set_default_timeout(5500)
    page.add_init_script(INIT.replace('FIXTURE', json.dumps(f, ensure_ascii=False)))
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    loc = page.locator
    el = lambda k: loc('#ry-'+k)
    op = '[data-file-rate="dig"]'

    def fits(label):
        if output:
            page.screenshot(path=str(output / f'rate-copy-{label}-{width}.png'))
        issues = page.evaluate("""()=>[...document.querySelectorAll(
          '.dialog,#rate-copy,.ry-row,.ry-row .btn,.rate-row .input-line,[data-file-rate],#ry-scroll,.heading-actions')]
          .filter(e=>e.clientWidth&&(e.scrollWidth>e.clientWidth+1||
             (e.id!=='ry-scroll'&&e.scrollHeight>e.clientHeight+1)||e.getBoundingClientRect().bottom>innerHeight+1))
          .map(e=>[e.id,e.className,e.scrollWidth,e.clientWidth,e.scrollHeight,e.clientHeight])""")
        assert not issues, (label, width, issues)

    try:
        page.goto((APP/'dist/index.html').as_uri()+'?page=world')
        page.evaluate("async()=>{navigate('world','rates');await CTWLive.refresh()}")
        page.wait_for_selector(op)
        assert loc('[data-file-rate]').count() == 10
        assert not page.evaluate("__calls.includes('get_rate_copy_catalog')")
        fits('entry')
        assert page.evaluate("""()=>{const el=document.querySelector('.main');
            return el.clientHeight+1>=el.scrollHeight}"""), 'rates page needs vertical scroll'
        page.click(op)
        page.wait_for_selector('[data-ry]')
        assert loc('[data-ry]').count() == 35 and el('bundle').is_disabled()
        el('all').check()
        assert '已选 84' in el('range').inner_text()
        el('next').click()
        assert loc('[data-ry] input:checked').count() == 35
        el('amount').fill('0.5')
        el('commit').click()
        assert el('count').inner_text() == '草稿 84 项'
        assert not page.evaluate("__calls.includes('preview_rate_copy')")
        el('review').click()
        assert el('bundle').is_enabled() and '1 项不变' in el('status').inner_text()
        assert el('group').input_value() == 'draft'
        assert loc('[data-ry]').first.locator('td').last.inner_text() == '不变'
        fits('review')
        el('query').fill('dirt_83')
        loc('[data-ry] input').check()
        assert el('bundle').is_disabled()
        el('commit').click()
        assert el('count').inner_text() == '草稿 83 项'
        el('undo').click()
        assert el('count').inner_text() == '草稿 84 项' and el('bundle').is_disabled()
        page.evaluate("__F.preview_rate_copy.document.project.changes[0].after='9'")
        el('review').click()
        assert '不一致' in el('status').inner_text() and el('bundle').is_disabled()
        page.evaluate('r=>__F.preview_rate_copy=r', report)
        el('review').click()
        el('bundle').click()
        assert el('bundle').inner_text() == '查看整合'
        el('bundle').click()
        assert loc('#xb-total').inner_text() == '1 类 · 1 份 XML'
        loc('#xb-list summary').click()
        assert loc('.xb-diff').count() == 60
        loc('[data-xb-more]').click()
        assert loc('.xb-diff').count() == 83
        loc('[data-xb-resume]').click()
        assert el('resume').is_visible() and el('count').inner_text() == '草稿 84 项'
        fits('resume')
        page.evaluate("__F.preview_rate_copy.unchanged=[]; __F.preview_rate_copy.document.revision='7'.repeat(64)")
        el('resume').click()
        assert '未替换' in el('status').inner_text() and el('count').inner_text() == '草稿 84 项'
        page.evaluate("__F.preview_rate_copy.document.revision='4'.repeat(64)")
        el('resume').click()
        assert el('resume').is_hidden() and el('count').inner_text() == '草稿 83 项'
        assert el('group').input_value() == 'draft' and el('bundle').inner_text() == '查看整合'
        el('undo').click()
        assert el('count').inner_text() == '草稿 84 项'
        el('back').click()
        assert loc('#xb-total').inner_text() == '1 类 · 1 份 XML'
        page.evaluate("__F.get_rate_copy_catalog.rows.filter(x=>x.field==='dig').forEach(x=>x.file_revision='f'.repeat(64))")
        loc('[data-xb-resume]').click()
        assert '未载入' in el('status').inner_text() and el('bundle').is_disabled()
        el('back').click()
        assert loc('#xb-total').inner_text() == '1 类 · 1 份 XML'
        page.click('.dialog-head [data-action="close-dialog"]')
        page.click('[data-file-rate="capacity"]')
        assert el('review').is_disabled() and el('count').inner_text() == '草稿 0 项'
        el('mode').select_option('fixed')
        el('amount').fill('257')
        el('all').check()
        el('commit').click()
        assert '256' in el('status').inner_text() and el('review').is_disabled()
        assert not page.evaluate("__calls.some(k=>['export_xml_bundle','set_ctw_enhancement','open_xml_bundle'].includes(k))")
        assert not errors, errors
        print('OK', width, height, 'cross-page 84, unchanged 1, resume 83, conflicting draft, forged results, stale source and capacity guard')
    except Exception:
        if output:
            page.screenshot(path=str(output / f'rate-copy-failure-{width}.png'))
        print(errors, el('status').all_text_contents())
        raise
    finally:
        page.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path)
    output = parser.parse_args().output
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=CHROME, headless=True)
        for width, height in [(1100, 680), (1280, 760), (1600, 1000)]:
            scenario(browser, output, width, height)
        browser.close()
