impl < __Context > :: bincode :: Decode < __Context > for CardConfig
{
    fn decode < __D : :: bincode :: de :: Decoder < Context = __Context > >
    (decoder : & mut __D) ->core :: result :: Result < Self, :: bincode ::
    error :: DecodeError >
    {
        core :: result :: Result ::
        Ok(Self
        {
            range : :: bincode :: Decode :: decode(decoder) ?, flop : ::
            bincode :: Decode :: decode(decoder) ?, turn : :: bincode ::
            Decode :: decode(decoder) ?, river : :: bincode :: Decode ::
            decode(decoder) ?,
        })
    }
} impl < '__de, __Context > :: bincode :: BorrowDecode < '__de, __Context >
for CardConfig
{
    fn borrow_decode < __D : :: bincode :: de :: BorrowDecoder < '__de,
    Context = __Context > > (decoder : & mut __D) ->core :: result :: Result <
    Self, :: bincode :: error :: DecodeError >
    {
        core :: result :: Result ::
        Ok(Self
        {
            range : :: bincode :: BorrowDecode ::< '_, __Context >::
            borrow_decode(decoder) ?, flop : :: bincode :: BorrowDecode ::<
            '_, __Context >:: borrow_decode(decoder) ?, turn : :: bincode ::
            BorrowDecode ::< '_, __Context >:: borrow_decode(decoder) ?, river
            : :: bincode :: BorrowDecode ::< '_, __Context >::
            borrow_decode(decoder) ?,
        })
    }
}