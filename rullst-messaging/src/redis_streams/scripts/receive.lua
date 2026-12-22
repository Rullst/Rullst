return mutate(function(timestamp)
    local group, limit, lease = ARGV[5], number(ARGV[6]), number(ARGV[7])
    if not group_guard(group) then return {'subscription'} end
    local ready, state = group_keys(group)
    local candidates = call('ZRANGEBYSCORE', ready, '-inf', timestamp, 'LIMIT', 0, limit)
    local response = {'ok'}
    local bytes = 0
    -- Finished last, so that every kind of read a live entry needs is made
    -- before the first write.
    local exhausted = {}
    for _, entry in ipairs(candidates) do
        local seq = sequence_of(entry)
        local stored = call('HGET', state, seq)
        local data = stored and cjson.decode(stored) or {0, '', 0, '', 0}
        local attempts = number(data[1])
        if attempts >= max_attempts then
            exhausted[#exhausted + 1] = {seq, data}
        else
            local wire = frame(seq)
            if bytes + #wire > 4194304 then break end
            local token = ARGV[7 + #response]
            if not token or call('HEXISTS', tokens, token) ~= 0 then error('lease collision') end
            if data[2] ~= '' then write('HDEL', tokens, data[2]) end
            local expires = timestamp + lease
            local attempt = attempts + 1
            write('HSET', state, seq, cjson.encode({attempt, token, text(expires), '', 0}))
            write('HSET', tokens, token, cjson.encode({group, seq}))
            write('ZADD', ready, expires, entry)
            response[#response + 1] = {wire, attempt, text(expires), token}
            bytes = bytes + #wire
        end
    end
    for _, entry in ipairs(exhausted) do
        finish_delivery(group, entry[1], entry[2], 'delivery.max_attempts', timestamp)
    end
    return response
end)
