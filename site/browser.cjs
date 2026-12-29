const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const { chromium } = require('playwright');

const output = path.resolve(__dirname, '../dist/site-proofs');
const sizes = [[320,640],[390,844],[768,1024],[1024,768],[1280,800],[1536,1024],[1920,1080],[2560,1440]];
const pages = ['/', '/how-it-works/', '/guide/', '/sources/', '/commands/', '/research/', '/404.html'];
const issues = new Set();
const check = (value, message) => { if (!value) issues.add(message); };

async function review(browser) {
  const server = spawn('python3', [path.join(__dirname, 'serve.py'), '0', '--public'],
    {stdio:['ignore','pipe','ignore']});
  try {
    const base = (await once(server.stdout,'data'))[0].toString().trim();
    const context = await browser.newContext({baseURL:base, colorScheme:'light', reducedMotion:'reduce'});
    await context.route('**/*', route => {
      const url = route.request().url();
      if (url.startsWith(base)) return route.continue();
      issues.add('External request ' + url);
      return route.abort();
    });
    const page = await context.newPage();
    page.on('pageerror', error => issues.add(error.message));
    page.on('response', response => {
      if (response.status() >= 400 && !response.url().endsWith('/unknown/deep/path/')) issues.add(response.url());
    });
    const theme = () => page.locator('html').getAttribute('data-mode');
    for (const [width,height] of sizes) {
      await page.setViewportSize({width,height});
      for (const mode of ['day','night']) {
        await page.emulateMedia({colorScheme:mode === 'night' ? 'dark' : 'light'});
        for (const route of pages) {
          const name = (route.replaceAll('/', '').replace('.html', '') || 'home') + '-' + mode + '-' + width;
          await page.goto(route);
          await page.evaluate(() => document.fonts.ready);
          assert.equal(await theme(),mode);
          if (route === '/') {
            const faces = await page.evaluate(() => ['.brand','nav','h1','h2','.hero p','.primary','small'].map(
              selector=>getComputedStyle(document.querySelector(selector)).fontFamily.split(',')[0].replaceAll('"','')
            ));
            assert.deepEqual(faces, ['Vault Alarm','Vault Alarm','Vault Alarm','Vault Alarm',
              'Atkinson Hyperlegible','Atkinson Hyperlegible','Berkeley Mono']);
          }
          const details = await page.evaluate(() => ({
            width:document.documentElement.scrollWidth,
            fonts:[...document.fonts].filter(f=>f.status==='loaded').map(f=>f.family.replaceAll('"','')),
            heading:getComputedStyle(document.querySelector('h1')).fontFamily,
            art:performance.getEntriesByType('resource').filter(r=>r.name.includes('coast-')).map(r=>r.name),
            h1:document.querySelector('h1').textContent.replace(/\s+/g,' ').trim(),
          }));
          assert.ok(await page.locator('h1,h2').evaluateAll(nodes =>
            nodes.every(el => getComputedStyle(el).transform === 'none')),name+' heading transform');
          check(details.width<=width,name+' overflow '+details.width);
          check(details.heading.startsWith('"Vault Alarm"') && details.fonts.includes('Vault Alarm'),name+' display font');
          for (const face of ['Berkeley Mono','Atkinson Hyperlegible']) check(details.fonts.includes(face),name+' '+face);
          if (route==='/') {
            const layout = await page.locator('.hero').evaluate(el => {
              const coast = getComputedStyle(el, innerWidth <= 1000 ? '::after' : null);
              const paper = getComputedStyle(document.documentElement);
              const viewport = document.documentElement.clientWidth;
              const rect = el.getBoundingClientRect();
              const links = document.querySelectorAll('footer a');
              const gap = links[1].getBoundingClientRect().left - links[0].getBoundingClientRect().right;
              return rect.width === Math.min(viewport, 1920) && Math.abs(rect.x * 2 + rect.width - viewport) < 1 &&
                coast.backgroundRepeat === 'no-repeat' && coast.backgroundImage.includes('coast-') &&
                paper.backgroundRepeat === 'repeat' && paper.backgroundImage.includes('-grain.png') && gap <= 36;
            });
            check(layout,name+' sheet, artwork or footer spacing');
            assert.equal(details.h1,'Find your way around Freenet.');
            check(details.art.length===1 && details.art[0].endsWith('coast-'+mode+'.webp'),name+' loaded '+details.art);
            const clip = await page.locator('.process').evaluate(svg=>{
              const bounds=svg.getBoundingClientRect();
              return [...svg.querySelectorAll('text')].some(t=>t.getBoundingClientRect().right>bounds.right);
            });
            check(!clip,name+' diagram text clipped');
          } else assert.equal(details.art.length,0);
          if (route==='/' || route==='/guide/' || width===390 || width===1536) {
            await page.screenshot({path:path.join(output,name+'.png'),fullPage:true});
          }
          if (width===320 || width===1536) {
            await page.addScriptTag({path:require.resolve('axe-core/axe.min.js')});
            const violations = await page.evaluate(async () => {
              const results = await axe.run({runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21aa']}});
              return results.violations.map(v=>v.id+' '+v.nodes.map(n=>n.target.join(' ')).join(','));
            });
            violations.forEach(v=>issues.add(route+' '+mode+' '+v));
          }
        }
      }
      console.log('Public build',width);
    }
    await page.setViewportSize({width:768,height:512});
    // 1536 × 1024 at 200% browser zoom has a 768 × 512 CSS viewport.
    await page.goto('/');
    await page.evaluate(()=>document.fonts.ready);
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
    await page.goto('/guide/');
    await page.keyboard.press('Tab');
    assert.equal(await page.evaluate(()=>document.activeElement.className),'skip');
    await page.keyboard.press('Enter');
    assert.equal(await page.evaluate(()=>document.activeElement.localName),'main');
    await page.goto('/sources/');
    const assertOrange = async locator => assert.ok(await locator.evaluate(el => {
      const style = getComputedStyle(el);
      return style.color === getComputedStyle(document.querySelector('small')).color &&
        style.textDecorationLine === 'none';
    }));
    await assertOrange(page.locator('nav [aria-current]'));
    const next = page.locator('.next a');
    await next.hover();
    await assertOrange(next);
    await next.click();
    assert.equal(new URL(page.url()).pathname,'/commands/');
    const tab = await context.newPage();
    await tab.goto('/guide/');
    assert.equal(await tab.locator('h1').textContent(),'Guide');
    await tab.close();
    await page.goBack();
    assert.equal(new URL(page.url()).pathname,'/sources/');
    await page.goForward();
    assert.equal(new URL(page.url()).pathname,'/commands/');
    await page.emulateMedia({colorScheme:'light'});
    assert.equal(await theme(),'day');
    await page.getByRole('button',{name:'Use dark theme'}).click();
    await page.reload();
    assert.equal(await page.getByRole('button',{name:'Use light theme'}).count(),1);
    assert.equal(await theme(),'night');
    await page.getByText('Use system theme').click();
    assert.equal(await theme(),'day');
    await page.emulateMedia({colorScheme:'dark'});
    await page.waitForSelector('html[data-mode=night]');
    assert.equal(await page.getByText('Directory').getAttribute('href'),'https://freenet.getmoist.dev/');
    const missing = await page.goto('/unknown/deep/path/');
    assert.equal(missing.status(),404);
    assert.equal(await page.locator('h1').innerText(),'Lost at sea.');
    await page.locator('.next a').click();
    assert.equal(new URL(page.url()).pathname,'/guide/');
    await context.grantPermissions(['clipboard-read','clipboard-write']);
    await page.locator('.copy').first().click();
    assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),await page.locator('pre').first().textContent());
    await page.addInitScript(()=>{Object.defineProperty(window,'localStorage',{get(){throw Error('blocked')}})});
    await page.goto('/');
    await page.locator('.toggle').click();
    assert.equal(await theme(),'day');
    await context.close();
    const plain=await browser.newPage({javaScriptEnabled:false,colorScheme:'dark',viewport:{width:320,height:640}});
    await plain.goto(base);
    assert.equal(await plain.locator('.toggle').isVisible(),false);
    assert.match(await plain.locator('.hero').evaluate(el=>getComputedStyle(el,'::after').backgroundImage),/coast-night/);
    await plain.locator('.primary').click();
    assert.equal(new URL(plain.url()).pathname,'/guide/');
    await plain.close();
    const icon=await browser.newPage({viewport:{width:90,height:48}});
    await icon.setContent('<body style="background:#fbf1c7"><img width="16" src="'+base+'assets/favicon.svg"> <img width="32" src="'+base+'assets/favicon.svg">');
    await icon.screenshot({path:path.join(output,'favicon.png')});
    await icon.close();
  } finally { server.kill(); }
}

(async()=>{
  fs.mkdirSync(output,{recursive:true});
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM});
  try {
    await review(browser);
    assert.deepEqual([...issues],[]);
    console.log('Browser checks passed');
  } finally {await browser.close()}
})().catch(e=>{console.error([...issues],e);process.exitCode=1});
