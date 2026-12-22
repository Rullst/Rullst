if call('EXISTS', meta) == 0 then
    if ARGV[5] ~= '1' then return {'missing'} end
    -- Never overwrite remnants of a damaged namespace.
    for _, key in ipairs({log, records, idem, subscriptions, tokens, remaining}) do
        if call('EXISTS', key) ~= 0 then return {'corrupt'} end
    end
    local created = text(now())
    -- An empty stream persists after deleting its initial sentinel entry. A
    -- refused XADD leaves nothing behind, so it comes first.
    call('XADD', log, '1-0', 'wire', '')
    call('HSET', meta, 'signature', signature, 'dirty', '1', 'count', '0',
        'bytes', '0', 'sequence', '0', 'clock', created)
    for _, key in ipairs({records, idem, subscriptions, tokens, remaining}) do
        call('HSET', key, '_', signature)
    end
    call('XDEL', log, '1-0')
    call('HSET', meta, 'sequence', '1', 'dirty', '0')
end
local failure = guard()
if failure then return failure end
return {'ok', text(now())}
