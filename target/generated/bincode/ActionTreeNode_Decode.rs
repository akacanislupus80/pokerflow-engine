impl < __Context > :: bincode :: Decode < __Context > for ActionTreeNode
{
    fn decode < __D : :: bincode :: de :: Decoder < Context = __Context > >
    (decoder : & mut __D) ->core :: result :: Result < Self, :: bincode ::
    error :: DecodeError >
    {
        core :: result :: Result ::
        Ok(Self
        {
            player : :: bincode :: Decode :: decode(decoder) ?, board_state :
            :: bincode :: Decode :: decode(decoder) ?, amount : :: bincode ::
            Decode :: decode(decoder) ?, actions : :: bincode :: Decode ::
            decode(decoder) ?, children : :: bincode :: Decode ::
            decode(decoder) ?,
        })
    }
} impl < '__de, __Context > :: bincode :: BorrowDecode < '__de, __Context >
for ActionTreeNode
{
    fn borrow_decode < __D : :: bincode :: de :: BorrowDecoder < '__de,
    Context = __Context > > (decoder : & mut __D) ->core :: result :: Result <
    Self, :: bincode :: error :: DecodeError >
    {
        core :: result :: Result ::
        Ok(Self
        {
            player : :: bincode :: BorrowDecode ::< '_, __Context >::
            borrow_decode(decoder) ?, board_state : :: bincode :: BorrowDecode
            ::< '_, __Context >:: borrow_decode(decoder) ?, amount : ::
            bincode :: BorrowDecode ::< '_, __Context >::
            borrow_decode(decoder) ?, actions : :: bincode :: BorrowDecode ::<
            '_, __Context >:: borrow_decode(decoder) ?, children : :: bincode
            :: BorrowDecode ::< '_, __Context >:: borrow_decode(decoder) ?,
        })
    }
}