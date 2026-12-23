if call('EXISTS', meta) == 0 then
    if ARGV[5] ~= '1' then return {'missing'} end
    -- Never overwrite remnants of a damaged namespace.
    for _, key in ipairs({log, records, idem, subscriptions, tokens, remaining}) do
        if call('EXISTS', key) ~= 0 then return {'corrupt'} end
    end
    local created = text(now())
    -- An empty stream persists after deleting its initial sentinel entry. Until
    -- meta exists nothing marks an unfinished creation, so a refused XADD must
    -- leave nothing behind, and a refused HSET must take the stream with it.
    call('XADD', log, '1-0', 'wire', '')
    local reply = redis.pcall('HSET', meta, 'signature', signature, 'dirty', '1',
        'count', '0', 'bytes', '0', 'sequence', '0', 'clock', created)
    if type(reply) == 'table' and reply.err then
        local undone = redis.pcall('DEL', log)
        -- The stream remains, and every later open reports it as a remnant.
        if type(undone) == 'table' and undone.err then return {'corrupt'} end
        error(reply, 0)
    end
    for _, key in ipairs({records, idem, subscriptions, tokens, remaining}) do
        call('HSET', key, '_', signature)
    end
    call('XDEL', log, '1-0')
    call('HSET', meta, 'sequence', '1', 'dirty', '0')
end
local failure = guard()
if failure then return failure end
return {'ok', text(now())}
