import { readFile } from 'node:fs/promises';
import { crc32 } from 'node:zlib';
import { test, expect, type Page } from '@playwright/test';

async function settled(page: Page) {
  await expect(page.locator('#compute-status')).toHaveAttribute('data-state', 'settled');
}

test('runs the actual engine, edits a graph, and inspects a unique root', async ({ page }, info) => {
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/');
  await settled(page);
  await expect(page.locator('#compute-status')).toContainText(/WebGL2|Canvas 2D/);
  await expect(page.locator('.cell-meta').nth(1)).toContainText('unresolved');
  await page.screenshot({ path: info.outputPath('workspace.png') });
  const expression = page.getByRole('textbox', { name: 'Expression', exact: true }).first();
  await expression.fill('x^2-2');
  await page.getByLabel('Operation').selectOption('roots');
  await page.getByLabel('Lower / x').fill('1');
  await page.getByLabel('Upper', { exact: true }).fill('2');
  await page.getByRole('button', { name: 'Calculate' }).click();
  await expect(page.locator('#evidence-result')).toContainText('root certificate');
  await expect(page.locator('#evidence-result')).toContainText('1.414213562373');
  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download evidence' }).click();
  const download = await downloadPromise;
  await download.saveAs(info.outputPath(download.suggestedFilename()));
  await page.getByRole('button', { name: 'Table', exact: true }).click();
  await expect(page.getByRole('table')).toBeVisible();
  await expect(page.getByRole('row')).toHaveCount(18);
  expect(errors).toEqual([]);
});

test('cancels superseded work and restores saved edits across reload', async ({ page }) => {
  await page.goto('/');
  await settled(page);
  const input = page.getByRole('textbox', { name: 'Expression', exact: true }).first();
  await input.fill('sin(1000000*x)/(x^2-x^2)');
  await page.waitForTimeout(42);
  await input.fill('x^2+?');
  await expect(page.locator('.cell-meta').first()).toContainText('Unexpected character');
  await input.fill('sqrt(x)');
  await settled(page);
  await expect(page.locator('.cell-meta').first()).not.toContainText('Unexpected character');
  await expect(page.locator('#save-status')).toContainText('Saved locally');
  await page.reload();
  await settled(page);
  await expect(input).toHaveValue('sqrt(x)');
  const before = await page.locator('#view-range').textContent();
  await page.getByRole('region', { name: 'Interactive graph' }).focus();
  await page.keyboard.press('+');
  await expect(page.locator('#view-range')).not.toHaveText(before!);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.locator('#view-range')).toHaveText(before!);
});

test('loads a gallery example, keyboard edits, and avoids narrow overflow', async ({ page }, info) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  await page.getByRole('button', { name: 'Explorations' }).click();
  await expect(page.locator('#gallery-list button')).toHaveCount(58);
  await page.getByRole('button', { name: /^Repeated roots/ }).click();
  await expect(page.getByRole('textbox', { name: 'Document title' })).toHaveValue('Repeated roots');
  await settled(page);
  await page.getByRole('button', { name: 'Calculate' }).click();
  await expect(page.locator('#evidence-result')).toContainText('total multiplicity 5');
  const input = page.getByRole('textbox', { name: 'Expression', exact: true }).first();
  await input.focus();
  await page.keyboard.press('End');
  await page.getByRole('button', { name: 'Insert ^', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(input).toBeFocused();
  await expect(input).toHaveValue(/\^$/);
  await expect(page.locator('.cell-meta').first()).toContainText('Expected an expression');
  const widths = await page.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
  expect(widths[0]).toBeLessThanOrEqual(widths[1]);
  await page.screenshot({ path: info.outputPath('narrow.png'), fullPage: true });
});

for (const primary of [null, '']) {
  test(`recovers an autosave when the main key is ${primary === null ? 'missing' : 'empty'}`, async ({ page }) => {
    await page.addInitScript(value => {
      const key = 'lucent.workspace.v2';
      if (value === null) localStorage.removeItem(key);
      else localStorage.setItem(key, value);
      localStorage.setItem('lucent.recovery.v2', JSON.stringify({
        version: 2, title: 'Recovered graph',
        cells: [{ id: 'backup-plot', mode: 'explicit', source: 'x^2', color: '#255e50' }],
      }));
    }, primary);
    await page.goto('/');
    await expect(page.getByRole('textbox', { name: 'Document title' })).toHaveValue('Recovered graph');
    await expect(page.getByRole('textbox', { name: 'Expression', exact: true }).first()).toHaveValue('x^2');
    await expect(page.locator('#save-status')).toHaveText('Recovered the last valid autosave');
  });
}

test('imports a legacy document and reports corruption without losing the workspace', async ({ page }) => {
  await page.goto('/');
  await page.locator('#file').setInputFiles({
    name: 'v1.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify({
      version: 1, title: 'Migrated example', cells: [{ expr: 'x/3' }],
    })),
  });
  const title = page.getByRole('textbox', { name: 'Document title' });
  await expect(title).toHaveValue('Migrated example');
  await page.locator('#file').setInputFiles({ name: 'broken.json', mimeType: 'application/json', buffer: Buffer.from('{') });
  await expect(page.locator('#save-status')).not.toHaveText('Saved locally');
  await expect(title).toHaveValue('Migrated example');
});

test('renders a spatial exploration and supports keyboard camera controls', async ({ page }, info) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Explorations' }).click();
  await page.getByRole('button', { name: /^Sphere isosurface/ }).click();
  await settled(page);
  await expect(page.getByRole('heading', { name: 'Spatial canvas' })).toBeVisible();
  await expect(page.locator('#compute-status')).toContainText('approximate topology');
  const host = page.getByRole('region', { name: 'Interactive 3D mesh' });
  await host.focus();
  const before = await page.locator('#spatial-canvas').evaluate((c: HTMLCanvasElement) => c.toDataURL());
  await page.keyboard.press('ArrowLeft');
  await expect.poll(() => page.locator('#spatial-canvas').evaluate((c: HTMLCanvasElement) => c.toDataURL())).not.toBe(before);
  await page.screenshot({ path: info.outputPath('spatial.png') });
  await page.getByRole('button', { name: 'Graph', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Graph canvas' })).toBeVisible();
});

test('computes real complex and ODE layers from editable gallery inputs', async ({ page }, info) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Explorations' }).click();
  await page.getByRole('button', { name: /^The logarithm cut/ }).click();
  await settled(page);
  await expect(page.locator('.cell-meta').first()).toContainText('samples');
  await page.screenshot({ path: info.outputPath('complex.png') });
  await page.getByRole('button', { name: 'Explorations' }).click();
  await page.getByRole('button', { name: /^Trajectory event/ }).click();
  await settled(page);
  await expect(page.locator('.cell-meta').first()).toContainText('event bracketed');
  await page.getByRole('textbox', { name: 'Event residual' }).fill('x');
  await settled(page);
  await expect(page.locator('.cell-meta').first()).toContainText('event bracketed');
});

test('links editable observations to regression residuals and uncertainty', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Explorations' }).click();
  await page.getByRole('button', { name: /^Residual pattern in a line fit/ }).click();
  await expect(page.getByRole('heading', { name: 'Polynomial fit' })).toBeVisible();
  await expect(page.getByRole('columnheader', { name: 'Standard error' })).toBeVisible();
  await expect(page.getByRole('img', { name: 'Residuals by input' })).toBeVisible();
  await page.getByRole('spinbutton', { name: 'Polynomial degree' }).fill('2');
  await page.getByRole('spinbutton', { name: 'Polynomial degree' }).press('Tab');
  await expect(page.getByRole('table', { name: 'Estimated coefficients' }).getByRole('row')).toHaveCount(4);
});

test('reconstructs exported geometry metadata from JSON, SVG and PNG', async ({ page }) => {
  await page.goto('/');
  await settled(page);
  const exportFile = async (label: string) => {
    await page.getByRole('button', { name: 'Export', exact: false }).click();
    const pending = page.waitForEvent('download');
    await page.getByRole('button', { name: label, exact: true }).click();
    return await readFile((await (await pending).path())!);
  };
  const json = JSON.parse((await exportFile('Plot data JSON')).toString());
  expect(json.layers.length).toBe(3);
  expect(json.layers[1].claim.result.cells.some((cell: { kind: string }) => cell.kind === 'unresolved')).toBe(true);
  const svg = (await exportFile('Plot SVG')).toString();
  const fromSvg = await page.evaluate(svg => {
    const parsed = new DOMParser().parseFromString(svg, 'image/svg+xml');
    return JSON.parse(parsed.querySelector('metadata')!.textContent!);
  }, svg);
  expect(fromSvg).toEqual(json);
  const png = await exportFile('Plot PNG');
  expect(png.subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a');
  let text = '';
  for (let offset = 8; offset < png.length; ) {
    const length = png.readUInt32BE(offset);
    const data = png.subarray(offset + 8, offset + 8 + length);
    const tag = png.subarray(offset + 4, offset + 8);
    expect(crc32(Buffer.concat([tag, data]))).toBe(png.readUInt32BE(offset + 8 + length));
    if (tag.toString() === 'iTXt' && data.subarray(0, 7).toString() === 'Lucent\0') text = data.subarray(11).toString();
    offset += length + 12;
  }
  expect(JSON.parse(text)).toEqual(json);
});

test('cancels a graph drag without committing the viewport', async ({ page }) => {
  await page.goto('/');
  const plot = page.getByRole('region', { name: 'Interactive graph' });
  const range = page.locator('#view-range');
  await expect(range).toHaveText('x [-8, 8]');
  const box = (await plot.boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await plot.evaluate(node => node.addEventListener('pointerdown', e => {
    node.dataset.testPointer = String((e as PointerEvent).pointerId);
  }, { once: true }));
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 75, y, { steps: 4 });
  await expect(range).not.toHaveText('x [-8, 8]');
  const pointerId = Number(await plot.getAttribute('data-test-pointer'));
  await plot.dispatchEvent('pointercancel', { pointerId, clientX: x + 75, clientY: y });
  await page.mouse.up();
  await expect(range).toHaveText('x [-8, 8]');
  await expect(page.getByRole('button', { name: 'Undo', exact: true })).toBeDisabled();
});
