import test from 'node:test';
import assert from 'node:assert/strict';
import { wireJson } from './src/wire-json.ts';

test('array holes retain their positions as JSON nulls', () => {
  const values = Array(4);
  values[1] = -0;
  values[3] = undefined;
  const decoded = JSON.parse(wireJson({ samples: values }));
  assert.equal(decoded.samples.length, 4);
  assert.equal(decoded.samples[0], null);
  assert.ok(Object.is(decoded.samples[1], -0));
  assert.equal(decoded.samples[2], null);
  assert.equal(decoded.samples[3], null);
});

test('empty, dense and nested arrays preserve JSON shape and signed zero', () => {
  const value = { a: [], b: [0, [-0, undefined]], omitted: undefined };
  assert.equal(wireJson(value), '{"a":[],"b":[0,[-0.0,null]]}');
  assert.equal(wireJson(Array(1)), '[null]');
});

test('unsupported wire values cannot silently produce malformed JSON', () => {
  for (const value of [undefined, Symbol('invalid'), () => 1,
                       { payload: () => 1 }, { payload: Symbol('invalid') },
                       [1, () => 1], [Symbol('invalid')]]) {
    assert.throws(() => wireJson(value), TypeError);
  }
  assert.equal(wireJson({ value: undefined, list: [undefined, -0] }), '{"list":[null,-0.0]}');
});

test('nonfinite numeric expressions are not silently aliased to null', () => {
  for (const n of [NaN, Infinity, -Infinity]) {
    assert.throws(() => wireJson(n), /finite/);
    assert.throws(() => wireJson({ x: [n] }), /finite/);
  }
  assert.equal(wireJson({ x: null, y: -0 }), '{"x":null,"y":-0.0}');
});
